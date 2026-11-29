import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

async function main(): Promise<void> {
  const [converterPath, htmlPath] = process.argv.slice(2);
  if (!converterPath || !htmlPath) {
    console.error("usage: convert.ts <html-to-jsx.ts> <input.html>");
    process.exit(2);
  }

  const { JSDOM } = createRequire(`${process.cwd()}/`)("jsdom");
  const dom = new JSDOM("<!doctype html><html><body></body></html>");
  const g = globalThis as any;
  g.window = dom.window;
  g.document = dom.window.document;

  const mod = await import(pathToFileURL(converterPath).href);
  const HTMLtoJSX = mod.default;
  const converter = new HTMLtoJSX({
    component: "function",
    componentName: "Screen",
    wrapperNode: "fragment",
  });
  process.stdout.write(converter.convert(readFileSync(htmlPath, "utf8")) + "\n");
}

main();
