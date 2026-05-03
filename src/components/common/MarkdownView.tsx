import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

export default function MarkdownView({ content }: { content: string }) {
  return (
    <div className="prose prose-invert max-w-none text-fg-primary text-sm leading-relaxed prose-headings:text-fg-primary prose-a:text-accent prose-code:text-fg-accent prose-code:bg-bg-tertiary prose-code:px-1 prose-code:py-0.5 prose-code:rounded prose-code:text-xs prose-pre:bg-bg-tertiary prose-pre:border prose-pre:border-border-subtle prose-pre:rounded prose-pre:p-3 prose-pre:overflow-x-auto prose-pre:text-xs">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          code({ className, children, ...rest }) {
            return (
              <code
                className={`${className ?? ""} bg-bg-tertiary px-1 py-0.5 rounded text-xs`}
                {...rest}
              >
                {children}
              </code>
            );
          },
          pre({ children }) {
            return (
              <pre className="bg-bg-tertiary border border-border-subtle rounded p-3 overflow-x-auto text-xs">
                {children}
              </pre>
            );
          },
          a({ href, children }) {
            return (
              <a href={href} target="_blank" rel="noreferrer" className="text-accent">
                {children}
              </a>
            );
          },
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
