import React from "react";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { FlyCatWorkbench } from "@/components/FlyCatWorkbench";
import { PreviewHostBridge } from "@/host/previewHostBridge";
import { PreviewTransport } from "@/transport/previewTransport";

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

describe("FlyCatWorkbench 完整暖纸工作台集成测试", () => {
  it("首次加载展示暖纸浅色主题、知识空间侧栏，展开目录后支持预览与复选框彻底解耦", async () => {
    const transport = new PreviewTransport();
    const hostBridge = new PreviewHostBridge();

    const { container } = render(
      <FlyCatWorkbench transport={transport} hostBridge={hostBridge} />
    );

    await waitFor(() => {
      expect(screen.getAllByText("研发知识库").length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText("研发规范")).toBeTruthy();
    });

    // 默认暖纸浅色主题
    expect(container.querySelector(".fds-root")?.getAttribute("data-theme")).toBe("light");

    // 展开「研发规范」文件夹
    fireEvent.click(screen.getByLabelText("展开 研发规范"));
    await waitFor(() => {
      expect(screen.getByText("研发 API 概览")).toBeTruthy();
    });

    // 勾选复选框不会触发右侧预览
    const checkbox = screen.getByRole("checkbox", { name: "选择 研发 API 概览" });
    fireEvent.click(checkbox);
    expect(checkbox.getAttribute("aria-checked")).toBe("true");
    expect(screen.queryByText(/这是一份已经同步到本地的飞书知识库文档预览/)).toBeNull();

    // 点击文档标题加载右侧 Markdown 预览（包含双宿内联本地图片 F-07）
    fireEvent.click(screen.getByText("研发 API 概览"));
    await waitFor(() => {
      expect(screen.getByText(/这是一份已经同步到本地的飞书知识库文档预览/)).toBeTruthy();
    });
    const img = container.querySelector(".fds-md-body img");
    expect(img?.getAttribute("src")).toContain("data:image/svg+xml;base64,");
  });

  it("未勾选任何节点时点击开始同步默认覆盖全部 3 个知识空间（F-02）并可在任务队列查看", async () => {
    const transport = new PreviewTransport();
    const createSpy = vi.spyOn(transport, "createSyncTask");
    const hostBridge = new PreviewHostBridge();

    render(<FlyCatWorkbench transport={transport} hostBridge={hostBridge} />);

    await waitFor(() => {
      expect(screen.getByText("研发规范")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /开始同步/ }));
    await waitFor(() => expect(createSpy).toHaveBeenCalledTimes(1));
    expect(createSpy.mock.calls[0][0].map((s) => s.spaceId)).toEqual([
      "kb-eng",
      "kb-product",
      "kb-ops"
    ]);

    // 切换到任务队列专题
    fireEvent.click(screen.getByRole("tab", { name: /任务队列/ }));
    await waitFor(() => {
      expect(screen.getByText(/同步任务队列/)).toBeTruthy();
    });
  });

  it("支持右键菜单与 Ctrl+, / Ctrl+K 快捷键", async () => {
    const transport = new PreviewTransport();
    const hostBridge = new PreviewHostBridge();

    render(<FlyCatWorkbench transport={transport} hostBridge={hostBridge} />);
    await waitFor(() => expect(screen.getByText("研发规范")).toBeTruthy());

    // 右键节点弹出暖纸自定义菜单
    fireEvent.contextMenu(screen.getByText("研发规范"));
    expect(screen.getByRole("menuitem", { name: /在飞书网页中打开/ })).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: /在所在目录打开终端/ })).toBeTruthy();

    // Esc 关闭右键菜单，Ctrl+, 打开双栏设置中心
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    await waitFor(() => {
      expect(screen.getByRole("dialog", { name: "设置中心" })).toBeTruthy();
    });
  });
});
