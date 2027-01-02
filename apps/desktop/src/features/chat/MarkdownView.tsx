import { memo, useMemo, type MouseEvent, type ReactNode } from "react";
import { transport } from "@/lib/transport";
import { CopyButton } from "@/ui";
import css from "./markdown.module.css";
import { inline, parse, tokens, type Block, type Inline } from "./markdown";

const HEADINGS = ["h3", "h3", "h4", "h5", "h6", "h6"] as const;

/** Un lien ouvre le navigateur du Mac, jamais une page dans l'app. */
function open(event: MouseEvent<HTMLAnchorElement>) {
  event.preventDefault();
  const url = event.currentTarget.href;
  void transport().then((app) => app.openUrl(url));
}

function spans(nodes: Inline[]): ReactNode {
  return nodes.map((node, index) => {
    switch (node.type) {
      case "text":
        return node.text;
      case "code":
        return (
          <code key={index} dir="ltr">
            {node.text}
          </code>
        );
      case "strong":
        return <strong key={index}>{spans(node.children)}</strong>;
      case "em":
        return <em key={index}>{spans(node.children)}</em>;
      case "strike":
        return <s key={index}>{spans(node.children)}</s>;
      case "link":
        return (
          <a key={index} href={node.href} title={node.href} onClick={open}>
            {spans(node.children)}
          </a>
        );
    }
  });
}

const text = (source: string) => spans(inline(source));

export function Code({ language = "", children }: { language?: string; children: string }) {
  const parts = useMemo(() => tokens(children, language), [children, language]);
  return (
    <div className={css.code}>
      <pre tabIndex={0}>
        <code>
          {parts.map((part, index) =>
            part.tone ? (
              <span key={index} data-tone={part.tone}>
                {part.text}
              </span>
            ) : (
              part.text
            ),
          )}
        </code>
      </pre>
      <CopyButton text={children} />
    </div>
  );
}

/**
 * Chaque bloc prend le sens de son texte. Une liste ou une citation décide pour ce qu'elle contient : le navigateur
 * ne regarde pas un paragraphe qui a déjà son propre `dir`, et les puces resteraient du mauvais côté.
 */
function render(blocks: Block[], dir?: "auto"): ReactNode {
  return blocks.map((block, index) => {
    switch (block.type) {
      case "heading": {
        const Tag = HEADINGS[block.level - 1] ?? "h6";
        return (
          <Tag key={index} dir={dir} data-level={block.level}>
            {text(block.text)}
          </Tag>
        );
      }
      case "paragraph":
        return (
          <p key={index} dir={dir}>
            {text(block.text)}
          </p>
        );
      case "code":
        return (
          <Code key={index} language={block.language}>
            {block.text}
          </Code>
        );
      case "list": {
        const Tag = block.start === undefined ? "ul" : "ol";
        return (
          <Tag key={index} dir={dir} start={block.start}>
            {block.items.map((item, at) => (
              <li key={at} data-checked={item.checked}>
                {render(item.blocks)}
              </li>
            ))}
          </Tag>
        );
      }
      case "quote":
        return (
          <blockquote key={index} dir={dir}>
            {render(block.blocks)}
          </blockquote>
        );
      case "table":
        return (
          <div key={index} className={css.table} tabIndex={0}>
            <table dir={dir}>
              <thead>
                <tr>
                  {block.head.map((cell, at) => (
                    <th key={at} style={{ textAlign: block.align[at] }}>
                      {text(cell)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {block.rows.map((row, line) => (
                  <tr key={line}>
                    {block.head.map((_, at) => (
                      <td key={at} style={{ textAlign: block.align[at] }}>
                        {text(row[at] ?? "")}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
      case "rule":
        return <hr key={index} />;
    }
  });
}

/** Réponse d'un agent. Rien n'y est interprété comme du HTML. */
export const Markdown = memo(function Markdown({ children }: { children: string }) {
  const blocks = useMemo(() => parse(children), [children]);
  return (
    <div className={css.markdown} data-selectable>
      {render(blocks, "auto")}
    </div>
  );
});
