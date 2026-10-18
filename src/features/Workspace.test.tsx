import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { RuleEditor } from "./RuleEditor";
import { draftOf, initialRule, geometryLabel, sizeRangeLabel } from "../lib/ui";
describe("规格面板与规则展示", () => {
  it("保留多格式顺序及真实比例数值，不显示原稿中取消的选项", () => {
    const draft = draftOf({
      ...initialRule,
      geometry: { mode: "ratio", width: 2, height: 3 },
      allowedFormats: ["bmp", "jpeg"],
    });
    const noop = () => {};
    const html = renderToStaticMarkup(
      <RuleEditor
        draft={draft}
        onChange={noop}
        disabled={false}
        store={null}
        selected=""
        onSelect={noop}
        name=""
        onName={noop}
        onSave={noop}
        onDelete={noop}
      />,
    );
    expect(html).toContain('value="2"');
    expect(html).toContain('value="3"');
    expect(html).toContain('BMP<span class="format-first">首选</span>');
    expect(html).not.toMatch(/WebP|TIFF|裁剪|EXIF|GPU/i);
  });
  it("无限边界和比例不会被展示成固定像素", () => {
    expect(geometryLabel(initialRule)).toBe("1 : 1 比例");
    expect(sizeRangeLabel(initialRule)).toBe("体积不限");
    expect(
      sizeRangeLabel({ ...initialRule, minBytes: 20480, maxBytes: 204800 }),
    ).toBe("20 – 200 KiB");
    expect(
      sizeRangeLabel({ ...initialRule, minBytes: 1, maxBytes: 204800 }),
    ).toBe("1 B – 200.00 KiB");
    expect(sizeRangeLabel({ ...initialRule, maxBytes: 204800 })).toBe(
      "≤ 200.00 KiB",
    );
    expect(sizeRangeLabel({ ...initialRule, minBytes: 20480 })).toBe(
      "≥ 20.00 KiB",
    );
  });
});
