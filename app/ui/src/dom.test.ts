import { expect, test } from "vitest";
import { morph } from "./dom";

const root = (html: string) => {
  const el = document.createElement("div");
  morph(el, html);
  return el;
};

test("unchanged elements stay the same element", () => {
  const el = root(`<h1>a</h1><button data-k="1" class="x">one</button>`);
  const button = el.querySelector("button");
  morph(el, `<h1>b</h1><button data-k="1" title="t">two</button>`);
  expect(el.querySelector("button")).toBe(button);
  expect(el.innerHTML).toBe(`<h1>b</h1><button data-k="1" title="t">two</button>`);
});

test("keyed elements are found again when others come and go", () => {
  const el = root(`<i data-k="1">1</i><i data-k="2">2</i><i data-k="3">3</i>`);
  const three = el.children[2];
  morph(el, `<i data-k="0">0</i><i data-k="3">3</i><i data-k="4">4</i>`);
  expect(el.children[1]).toBe(three);
  expect(el.textContent).toBe("034");
});

test("another kind of element takes the place of the old one", () => {
  const el = root(`<p>a</p>text`);
  morph(el, `<b>a</b>`);
  expect(el.innerHTML).toBe("<b>a</b>");
});

test("what someone is typing is left alone", () => {
  const el = root(`<input value="old">`);
  el.querySelector("input")!.value = "typed";
  morph(el, `<input value="old"><p>more</p>`);
  expect(el.querySelector("input")!.value).toBe("typed");
});

test("a switch used by hand still follows the settings", () => {
  const el = root(`<input type="checkbox" checked>`);
  const box = el.querySelector("input")!;
  box.checked = false;
  morph(el, `<input type="checkbox" checked>`);
  expect(box.checked).toBe(true);
});

test("two lines of one name stay two lines", () => {
  const el = document.createElement("ol");
  const two = `<li data-k="a">1</li><li data-k="a">2</li>`;
  morph(el, two);
  morph(el, two);
  expect(el.children).toHaveLength(2);
});
