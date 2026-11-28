import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu } from "lucide-react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { KillTarget } from "../types/processControl";
import type {
  CpuDetailMetric,
  GpuDetailMetric,
  MemoryDetailMetric,
} from "../types/resourceDetails";
import { CpuUsagePopover } from "./CpuUsagePopover";
import { DiskUsagePopover } from "./DiskUsagePopover";
import { GpuUsagePopover } from "./GpuUsagePopover";
import { KillProcessDialog } from "./KillProcessDialog";
import { MemoryUsagePopover } from "./MemoryUsagePopover";
import {
  DetailUsageBar,
  Metric,
  MetricsUnavailable,
  ResourceDetailPopover,
} from "./ResourceDetailPopover";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const mockInvoke = vi.mocked(invoke);

const sampleCpu: CpuDetailMetric = {
  modelName: "AMD EPYC 9654",
  usagePercent: 64.2,
  loadAvg1: 4.5,
  loadAvg5: 3.2,
  loadAvg15: 2.1,
  totalCores: 64,
  onlineCores: 64,
  avgClockGhz: 3.45,
  uptimeSeconds: 86_400 + 3_600,
  logicalCoreUsagePercent: [55.0, 73.4],
  topProcesses: [
    {
      pid: 1011,
      user: "alice",
      cpuPercent: 98.5,
      memoryPercent: 12.3,
      elapsedTime: "01:23:45",
      command: "python train.py --epochs 10",
    },
  ],
};

const sampleMemory: MemoryDetailMetric = {
  totalMiB: 262_144,
  usedMiB: 131_072,
  availableMiB: 131_072,
  freeMiB: 32_768,
  buffersMiB: 4_096,
  cachedMiB: 65_536,
  swapTotalMiB: 8_192,
  swapUsedMiB: 1_024,
  swapFreeMiB: 7_168,
  usagePercent: 50.0,
  topProcesses: [
    {
      pid: 2022,
      user: "bob",
      rssBytes: 8 * 1024 ** 3,
      vszBytes: 16 * 1024 ** 3,
      memoryPercent: 24.5,
      command: "vllm serve meta-llama",
    },
  ],
};

const sampleGpu: GpuDetailMetric = {
  index: 0,
  name: "NVIDIA H100 80GB HBM3",
  uuid: "GPU-1111",
  driverVersion: "550.90.07",
  gpuUtilPercent: 87,
  memoryUtilPercent: 60,
  memoryTotalMiB: 81_920,
  memoryUsedMiB: 49_152,
  memoryFreeMiB: 32_768,
  temperatureC: 68,
  powerDrawW: 410,
  powerLimitW: 700,
  fanSpeedPercent: 55,
  graphicsClockMHz: 1_980,
  memoryClockMHz: 2_619,
  pciBusId: "0000:17:00.0",
  persistenceMode: "Enabled",
  migMode: "Disabled",
  processes: [
    {
      gpuIndex: 0,
      gpuUuid: "GPU-1111",
      pid: 3033,
      user: "alice",
      processName: "python3",
      command: "python3 eval.py",
      usedMemoryMiB: 48_000,
    },
  ],
};

describe("ResourceDetailPopover", () => {
  let anchor: HTMLButtonElement;

  beforeEach(() => {
    mockInvoke.mockReset();
    anchor = document.createElement("button");
    document.body.appendChild(anchor);
  });

  afterEach(() => {
    anchor.remove();
  });

  it("portals the dialog, handles pop-out, and respects dismissal boundaries", () => {
    const onClose = vi.fn();
    const onPopOut = vi.fn();
    const keepOutside = document.createElement("div");
    keepOutside.setAttribute("data-keep-popover", "true");
    document.body.appendChild(keepOutside);

    render(
      <ResourceDetailPopover
        anchorRef={{ current: anchor }}
        ariaLabel="Test details"
        title="Test details"
        icon={<Cpu size={16} />}
        headerActions={<span>Header badge</span>}
        onClose={onClose}
        onPopOut={onPopOut}
      >
        <div>Body content</div>
      </ResourceDetailPopover>,
    );

    const dialog = screen.getByRole("dialog", { name: "Test details" });
    expect(dialog).toBeInTheDocument();
    expect(screen.getByText("Header badge")).toBeInTheDocument();
    expect(screen.getByText("Body content")).toBeInTheDocument();

    // Clicking inside the dialog, anchor, or a [data-keep-popover] element must not close.
    fireEvent.mouseDown(dialog);
    fireEvent.mouseDown(anchor);
    fireEvent.mouseDown(keepOutside);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();

    keepOutside.remove();

    // Without [data-keep-popover], Escape and outside mousedown dismiss the popover.
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(2);

    fireEvent.click(screen.getByRole("button", { name: "Open in separate window" }));
    expect(onPopOut).toHaveBeenCalledTimes(1);
  });

  it("renders DetailUsageBar, Metric, and MetricsUnavailable helpers accurately", () => {
    const { container } = render(
      <>
        <DetailUsageBar value={140} level="critical" ariaLabel="CPU bar" />
        <Metric label="Swap used" value="2 GiB" warning />
        <MetricsUnavailable error="SSH collector failed" />
      </>,
    );

    const bar = screen.getByRole("progressbar", { name: "CPU bar" });
    expect(bar).toHaveAttribute("aria-valuenow", "100");
    expect(container.querySelector(".warning")).not.toBeNull();
    expect(screen.getByText("Metrics unavailable")).toBeInTheDocument();
    expect(screen.getByText("SSH collector failed")).toBeInTheDocument();
  });

  it("renders CPU details loading state, process list, logical cores, and error state", () => {
    const onKillProcess = vi.fn();
    const { rerender } = render(
      <CpuUsagePopover
        metric={sampleCpu}
        thermal={null}
        loading
        anchorRef={{ current: anchor }}
        onClose={() => {}}
        onKillProcess={onKillProcess}
      />,
    );

    expect(screen.getByRole("dialog", { name: "CPU details" })).toBeInTheDocument();
    expect(screen.getByText("Refreshing")).toBeInTheDocument();
    expect(screen.getByText("AMD EPYC 9654")).toBeInTheDocument();
    expect(screen.getByText("64.2%")).toBeInTheDocument();
    expect(screen.getByText("CPU0")).toBeInTheDocument();
    expect(screen.getByText("python train.py --epochs 10")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "End process 1011" }));
    expect(onKillProcess).toHaveBeenCalledWith({
      pid: 1011,
      user: "alice",
      command: "python train.py --epochs 10",
    });

    rerender(
      <CpuUsagePopover
        metric={null}
        thermal={null}
        error="Failed to read /proc/stat"
        loading={false}
        anchorRef={{ current: anchor }}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText("Metrics unavailable")).toBeInTheDocument();
    expect(screen.getByText("Failed to read /proc/stat")).toBeInTheDocument();
  });

  it("renders Memory details loading state, swap growth warning, process list, and error state", () => {
    const onKillProcess = vi.fn();
    const { rerender } = render(
      <MemoryUsagePopover
        metric={sampleMemory}
        thermal={null}
        loading
        anchorRef={{ current: anchor }}
        onClose={() => {}}
        onKillProcess={onKillProcess}
      />,
    );

    expect(screen.getByRole("dialog", { name: "Memory details" })).toBeInTheDocument();
    expect(screen.getByText("Refreshing")).toBeInTheDocument();
    expect(screen.getByText("vllm serve meta-llama")).toBeInTheDocument();
    expect(screen.queryByText("Increasing")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "End process 2022" }));
    expect(onKillProcess).toHaveBeenCalledWith({
      pid: 2022,
      user: "bob",
      command: "vllm serve meta-llama",
    });

    // Increasing swap usage flags the swap warning badge.
    rerender(
      <MemoryUsagePopover
        metric={{ ...sampleMemory, swapUsedMiB: 2_048 }}
        thermal={null}
        loading={false}
        anchorRef={{ current: anchor }}
        onClose={() => {}}
        onKillProcess={onKillProcess}
      />,
    );
    expect(screen.getByText("Increasing")).toBeInTheDocument();

    rerender(
      <MemoryUsagePopover
        metric={null}
        thermal={null}
        error="Memory probe failed"
        loading={false}
        anchorRef={{ current: anchor }}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText("Memory probe failed")).toBeInTheDocument();
  });

  it("renders GPU and Disk detail popovers in loading and error states", () => {
    const { rerender } = render(
      <GpuUsagePopover
        metrics={[sampleGpu]}
        selectedGpuUuid={sampleGpu.uuid}
        onSelectedGpuUuidChange={() => {}}
        loading
        anchorRef={{ current: anchor }}
        onClose={() => {}}
      />,
    );
    expect(screen.getByRole("dialog", { name: "GPU details" })).toBeInTheDocument();
    expect(screen.getByText("Refreshing")).toBeInTheDocument();
    expect(screen.getByText("NVIDIA H100 80GB HBM3")).toBeInTheDocument();
    expect(screen.getByText("python3 eval.py")).toBeInTheDocument();

    rerender(
      <GpuUsagePopover
        metrics={[]}
        selectedGpuUuid={null}
        onSelectedGpuUuidChange={() => {}}
        error="nvidia-smi timed out"
        loading={false}
        anchorRef={{ current: anchor }}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText("nvidia-smi timed out")).toBeInTheDocument();

    render(
      <DiskUsagePopover
        disks={[]}
        thermal={null}
        thermalError="drive thermal probe timed out"
        ignoredFsTypes={[]}
        anchorRef={{ current: anchor }}
        onClose={() => {}}
      />,
    );
    expect(screen.getByRole("dialog", { name: "Disk details" })).toBeInTheDocument();
    expect(screen.getByText("Disk metrics unavailable")).toBeInTheDocument();
    expect(screen.getByText("drive thermal probe timed out")).toBeInTheDocument();
  });

  it("supports the kill-process confirmation flow without dismissing the parent popover", async () => {
    mockInvoke
      .mockResolvedValueOnce({
        pid: 1011,
        alive: true,
        user: "alice",
        command: "python train.py --epochs 10",
        startMarker: "start-1",
      })
      .mockResolvedValueOnce({ status: "sent", message: null })
      .mockResolvedValueOnce({
        pid: 1011,
        alive: false,
        user: "alice",
        command: "python train.py --epochs 10",
        startMarker: "start-1",
      });

    const onClose = vi.fn();
    const onDone = vi.fn();

    function PopoverWithKillFlow() {
      const [killTarget, setKillTarget] = useState<KillTarget | null>(null);
      return (
        <>
          <CpuUsagePopover
            metric={sampleCpu}
            thermal={null}
            loading={false}
            anchorRef={{ current: anchor }}
            onClose={onClose}
            onKillProcess={setKillTarget}
          />
          {killTarget && (
            <KillProcessDialog
              sessionId="gpu-1"
              target={killTarget}
              onClose={() => setKillTarget(null)}
              onDone={onDone}
            />
          )}
        </>
      );
    }

    render(<PopoverWithKillFlow />);

    fireEvent.click(screen.getByRole("button", { name: "End process 1011" }));

    const confirmButton = await screen.findByRole("button", { name: "End process" });
    await waitFor(() => expect(confirmButton).not.toBeDisabled());
    // Clicking inside the confirmation dialog must keep the parent popover open.
    fireEvent.mouseDown(confirmButton);
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.click(confirmButton);

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("signal_process", {
        sessionId: "gpu-1",
        pid: 1011,
        signal: "term",
        expectedStartMarker: "start-1",
      });
    });
    await waitFor(
      () => {
        expect(onDone).toHaveBeenCalledTimes(1);
      },
      { timeout: 3_000 },
    );
    expect(onClose).not.toHaveBeenCalled();
  });
});
