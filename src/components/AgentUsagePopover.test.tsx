import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentMetric } from "../types/gpu";
import { AgentDetailContent, AgentUsagePopover } from "./AgentUsagePopover";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const mockInvoke = vi.mocked(invoke);

function makeAgent(overrides: Partial<AgentMetric> = {}): AgentMetric {
  return {
    provider: "codex",
    displayName: "Codex",
    status: "active",
    rootPid: 4242,
    processCount: 3,
    user: "alice",
    cpuPercent: 12.5,
    memoryBytes: 256 * 1024 * 1024,
    elapsedSeconds: 3_720,
    sessionId: "sess_1234567890abcdef",
    cwd: "/workspace/project",
    model: "gpt-5.4",
    inputTokens: 12_000,
    outputTokens: 3_400,
    totalTokens: 15_400,
    contextUsedTokens: 20_000,
    contextWindowTokens: 200_000,
    contextUsedPercent: 10,
    contextRemainingTokens: 180_000,
    contextRemainingPercent: 90,
    lastRequestInputTokens: null,
    lastRequestOutputTokens: null,
    lastRequestCacheCreationTokens: null,
    lastRequestCacheReadTokens: null,
    costUsd: null,
    sessionDurationSeconds: null,
    snapshotAgeSeconds: 30,
    quota: {
      status: "available",
      source: "codex-app-server",
      capturedAt: 1_700_000_000,
      snapshotAgeSeconds: 30,
      message: null,
      limits: [
        {
          label: "primary",
          group: "Codex",
          modelNames: ["gpt-5.4"],
          remainingPercent: 72,
          usedPercent: 28,
          windowMinutes: 300,
          resetsAt: Math.floor(Date.now() / 1000) + 3_600,
          stale: false,
        },
        {
          label: "weekly",
          group: "Codex",
          modelNames: ["gpt-5.4"],
          remainingPercent: 18,
          usedPercent: 82,
          windowMinutes: 7 * 24 * 60,
          resetsAt: null,
          stale: true,
        },
      ],
      history: [],
    },
    subagents: [],
    backgroundTasks: [],
    ...overrides,
  };
}

describe("AgentUsagePopover", () => {
  let anchor: HTMLButtonElement;

  beforeEach(() => {
    mockInvoke.mockReset();
    anchor = document.createElement("button");
    document.body.appendChild(anchor);
  });

  afterEach(() => {
    anchor.remove();
  });

  it("renders the empty state with default guidance and custom errors", () => {
    const { rerender } = render(<AgentDetailContent sessionId="gpu-1" agents={[]} />);
    expect(screen.getByText("No AI agents detected")).toBeInTheDocument();
    expect(
      screen.getByText("Start agy, codex, or claude on this host to monitor it."),
    ).toBeInTheDocument();

    rerender(
      <AgentDetailContent sessionId="gpu-1" agents={[]} error="Agent collector timed out" />,
    );
    expect(screen.getByText("Agent collector timed out")).toBeInTheDocument();
  });

  it("renders active agent metrics, grouped rate limits, stale windows, and context details", () => {
    const agent = makeAgent();
    render(<AgentDetailContent sessionId="gpu-1" agents={[agent]} />);

    expect(screen.getAllByText("Codex").length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("gpt-5.4").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("active")).toBeInTheDocument();
    expect(screen.getByText("12.5%")).toBeInTheDocument();
    expect(screen.getByText("256.0 MiB")).toBeInTheDocument();
    expect(screen.getByText("4242")).toBeInTheDocument();
    expect(screen.getByText("1h 2m")).toBeInTheDocument();
    expect(screen.getByText("alice")).toBeInTheDocument();
    expect(screen.getByText("sess_123…abcdef")).toBeInTheDocument();
    expect(screen.getByText("/workspace/project")).toBeInTheDocument();

    expect(screen.getByText(/Live Codex account/)).toBeInTheDocument();
    expect(screen.getByText("5-hour limit")).toBeInTheDocument();
    expect(screen.getByText("72% remaining")).toBeInTheDocument();
    expect(screen.getByText("Weekly limit")).toBeInTheDocument();
    expect(screen.getByText("window reset")).toBeInTheDocument();
    expect(
      screen.getByText("Window rolled over — awaiting a new report"),
    ).toBeInTheDocument();

    expect(screen.getByText("90% remaining")).toBeInTheDocument();
    expect(screen.getByText("180K of 200K tokens left")).toBeInTheDocument();
    expect(screen.getByText("Session tokens")).toBeInTheDocument();
  });

  it("renders AGY usage history, subagents, background tasks, and /usage guidance when quota is empty", () => {
    const agyAgent = makeAgent({
      provider: "agy",
      displayName: "AGY",
      model: "gemini-3.1-pro",
      quota: {
        status: "unsupported",
        source: "agy-usage-tui",
        capturedAt: null,
        snapshotAgeSeconds: null,
        message: "Waiting for /usage snapshot",
        limits: [],
        history: [],
      },
      subagents: [{ name: "researcher", role: "explorer", status: "running" }],
      backgroundTasks: [{ name: "cargo test", role: null, status: "running" }],
    });

    render(<AgentDetailContent sessionId="gpu-1" agents={[agyAgent]} />);

    expect(screen.getByText("Waiting for /usage snapshot")).toBeInTheDocument();
    expect(screen.getByText("/usage")).toBeInTheDocument();
    expect(screen.getByText("Usage history")).toBeInTheDocument();
    expect(screen.getByText("researcher")).toBeInTheDocument();
    expect(screen.getByText("explorer")).toBeInTheDocument();
    expect(screen.getByText("cargo test")).toBeInTheDocument();
  });

  it("refreshes quota and displays success or error feedback", async () => {
    mockInvoke.mockResolvedValueOnce(undefined);
    const agent = makeAgent();
    render(<AgentDetailContent sessionId="gpu-1" agents={[agent]} />);

    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("refresh_agent_quota", {
        sessionId: "gpu-1",
        provider: "codex",
      });
    });
    expect(
      await screen.findByText(
        "Refresh requested. The next telemetry update will contain the new quota.",
      ),
    ).toBeInTheDocument();

    mockInvoke.mockRejectedValueOnce(new Error("SSH channel closed"));
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(await screen.findByText(/SSH channel closed/)).toBeInTheDocument();
  });

  it("configures Claude statusline when setup is required and renders Claude cost/last-request fields", async () => {
    mockInvoke.mockResolvedValueOnce({
      status: "configured",
      message: "Claude status line installed. Restart Claude to publish quota.",
    });

    const claudeAgent = makeAgent({
      provider: "claude",
      displayName: "Claude",
      model: "claude-opus-4-6",
      inputTokens: null,
      outputTokens: null,
      totalTokens: null,
      lastRequestInputTokens: 4_500,
      lastRequestCacheReadTokens: 12_000,
      lastRequestCacheCreationTokens: 800,
      lastRequestOutputTokens: 600,
      costUsd: 0.1234,
      sessionDurationSeconds: 900,
      quota: {
        status: "setup-required",
        source: "claude-statusline",
        capturedAt: null,
        snapshotAgeSeconds: null,
        message: "Install the GpuTerm statusLine helper to track Claude quota.",
        limits: [],
        history: [],
      },
    });

    render(<AgentDetailContent sessionId="gpu-1" agents={[claudeAgent]} />);

    expect(screen.getByText("$0.1234")).toBeInTheDocument();
    expect(screen.getByText("15m")).toBeInTheDocument();
    expect(screen.getByText("Last request")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Set up" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("configure_claude_quota_monitor", {
        sessionId: "gpu-1",
      });
    });
    expect(
      await screen.findByText(
        "Claude status line installed. Restart Claude to publish quota.",
      ),
    ).toBeInTheDocument();

    mockInvoke.mockRejectedValueOnce("permission denied");
    fireEvent.click(screen.getByRole("button", { name: "Set up" }));
    expect(await screen.findByText("permission denied")).toBeInTheDocument();
  });

  it("dismisses popover on Escape or outside click and supports pop-out", () => {
    const onClose = vi.fn();
    const onPopOut = vi.fn();

    render(
      <AgentUsagePopover
        sessionId="gpu-1"
        agents={[makeAgent()]}
        anchorRef={{ current: anchor }}
        onClose={onClose}
        onPopOut={onPopOut}
      />,
    );

    expect(screen.getByRole("dialog", { name: "AI DASH" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Open in separate window" }));
    expect(onPopOut).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
