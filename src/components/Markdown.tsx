// Minimal hand-rolled Markdown renderer (headings, bold, italic, inline code,
// code blocks, unordered/ordered lists, links, paragraphs). No external lib.

import type { ReactNode } from "react";
import { Fragment } from "react";

// Inline parser — supports **bold**, *italic*, `code`, [text](url).
const INLINE_RE = /(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/g;

function renderInline(text: string): ReactNode[] {
  const parts = text.split(INLINE_RE).filter((p) => p.length > 0);
  return parts.map((part, i) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return <strong key={i}>{part.slice(2, -2)}</strong>;
    }
    if (part.startsWith("*") && part.endsWith("*") && part.length > 2) {
      return <em key={i}>{part.slice(1, -1)}</em>;
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={i}
          className="rounded bg-neutral-800 px-1.5 py-0.5 font-mono text-[0.85em] text-dota-accent"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    const link = part.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
    if (link) {
      return (
        <a
          key={i}
          href={link[2]}
          target="_blank"
          rel="noreferrer"
          className="text-dota-accent underline decoration-dota-accent/40 hover:decoration-dota-accent"
        >
          {link[1]}
        </a>
      );
    }
    return <Fragment key={i}>{part}</Fragment>;
  });
}

interface Block {
  type: "p" | "h1" | "h2" | "h3" | "ul" | "ol" | "code";
  text?: string;
  items?: string[];
  lang?: string;
}

function parseBlocks(src: string): Block[] {
  const lines = src.replace(/\r\n/g, "\n").split("\n");
  const blocks: Block[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Fenced code block
    if (line.trim().startsWith("```")) {
      const lang = line.trim().slice(3).trim();
      const code: string[] = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        code.push(lines[i]);
        i += 1;
      }
      i += 1; // skip closing fence
      blocks.push({ type: "code", text: code.join("\n"), lang });
      continue;
    }

    if (line.trim() === "") {
      i += 1;
      continue;
    }

    const h = line.match(/^(#{1,3})\s+(.*)$/);
    if (h) {
      const level = h[1].length;
      blocks.push({ type: level === 1 ? "h1" : level === 2 ? "h2" : "h3", text: h[2] });
      i += 1;
      continue;
    }

    const ulItem = line.match(/^\s*[-*+]\s+(.*)$/);
    if (ulItem) {
      const items: string[] = [];
      while (i < lines.length && lines[i].match(/^\s*[-*+]\s+(.*)$/)) {
        items.push(lines[i].replace(/^\s*[-*+]\s+/, ""));
        i += 1;
      }
      blocks.push({ type: "ul", items });
      continue;
    }

    const olItem = line.match(/^\s*\d+[.)]\s+(.*)$/);
    if (olItem) {
      const items: string[] = [];
      while (i < lines.length && lines[i].match(/^\s*\d+[.)]\s+(.*)$/)) {
        items.push(lines[i].replace(/^\s*\d+[.)]\s+/, ""));
        i += 1;
      }
      blocks.push({ type: "ol", items });
      continue;
    }

    // Paragraph — accumulate until blank line or a block-starting line.
    const para: string[] = [line];
    i += 1;
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !/^(#{1,3})\s/.test(lines[i]) &&
      !/^\s*[-*+]\s+/.test(lines[i]) &&
      !/^\s*\d+[.)]\s+/.test(lines[i]) &&
      !lines[i].trim().startsWith("```")
    ) {
      para.push(lines[i]);
      i += 1;
    }
    blocks.push({ type: "p", text: para.join(" ") });
  }

  return blocks;
}

const HEADING_CLASSES: Record<string, string> = {
  h1: "text-lg font-semibold text-neutral-100",
  h2: "text-base font-semibold text-neutral-100",
  h3: "text-sm font-semibold text-neutral-200",
};

export default function Markdown({ source }: { source: string }) {
  const blocks = parseBlocks(source);
  return (
    <div className="space-y-3 text-sm leading-relaxed text-neutral-300">
      {blocks.map((block, idx) => {
        switch (block.type) {
          case "h1":
          case "h2":
          case "h3":
            return (
              <h4 key={idx} className={HEADING_CLASSES[block.type]}>
                {renderInline(block.text ?? "")}
              </h4>
            );
          case "ul":
            return (
              <ul key={idx} className="list-disc space-y-1 pl-5">
                {block.items?.map((item, j) => (
                  <li key={j}>{renderInline(item)}</li>
                ))}
              </ul>
            );
          case "ol":
            return (
              <ol key={idx} className="list-decimal space-y-1 pl-5">
                {block.items?.map((item, j) => (
                  <li key={j}>{renderInline(item)}</li>
                ))}
              </ol>
            );
          case "code":
            return (
              <pre
                key={idx}
                className="overflow-x-auto rounded-md bg-neutral-900 p-3 font-mono text-xs text-neutral-200"
              >
                {block.text}
              </pre>
            );
          default:
            return <p key={idx}>{renderInline(block.text ?? "")}</p>;
        }
      })}
    </div>
  );
}
