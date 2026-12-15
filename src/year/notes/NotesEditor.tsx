import { useEffect, useMemo, useState } from "react";
import { MarkdownEditor } from "@burrow/ui/markdown";
import { syntaxTree, type TagStyle } from "@codemirror/language";
import { Decoration, ViewPlugin, type DecorationSet, type EditorView, type ViewUpdate } from "@codemirror/view";
import type { EditorState, Extension } from "@codemirror/state";
import { tags } from "@lezer/highlight";

/** The syntax stays visible and dimmed; headings, emphasis, code and links are styled. */
const HIGHLIGHT: readonly TagStyle[] = [
  { tag: tags.heading1, fontWeight: "700", fontSize: "1.3em" },
  { tag: tags.heading2, fontWeight: "700", fontSize: "1.15em" },
  { tag: tags.heading, fontWeight: "700" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.monospace, fontFamily: "var(--font-mono)", backgroundColor: "var(--fill-subtle)", borderRadius: "3px" },
  { tag: [tags.link, tags.url], color: "var(--accent-text)" },
  { tag: [tags.processingInstruction, tags.angleBracket, tags.tagName], color: "var(--text-tertiary)" },
];

const KEYS = { underline: "Mod-u" };

/** Marks the line of the first horizontal rule, where the export splits the notes between its cover and its last
 *  pages (ADR 0103). A setext heading's underline is no rule, as in the export. */
function coverBreak(label: string): Extension {
  const mark = (state: EditorState): DecorationSet => {
    let at: number | null = null;
    syntaxTree(state).iterate({
      enter: (node) => {
        if (at !== null) return false;
        if (node.name === "HorizontalRule") at = node.from;
      },
    });
    if (at === null) return Decoration.none;
    const line = Decoration.line({ attributes: { class: "notes-editor__break", "data-label": label } });
    return Decoration.set([line.range(state.doc.lineAt(at).from)]);
  };
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = mark(view.state);
      }
      update(update: ViewUpdate) {
        if (update.docChanged || syntaxTree(update.startState) !== syntaxTree(update.state)) this.decorations = mark(update.state);
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );
}

interface Props {
  initial: string;
  /** A text saved elsewhere (or undone) that replaces the editor's. */
  outside?: string;
  label: string;
  hint: string;
  /** Names the split at the first rule. */
  breakLabel: string;
  onChange: (value: string) => void;
  onBlur: () => void;
}

/** Burrow's Markdown editor with Hamster's highlight, ⌘U for underline and the cover break. */
export function NotesEditor({ initial, outside, label, hint, breakLabel, onChange, onBlur }: Props) {
  // Only text from outside reaches the editor as its value; what is typed stays in it.
  const [shown, setShown] = useState(initial);
  useEffect(() => {
    if (outside !== undefined) setShown(outside);
  }, [outside]);
  const extensions = useMemo(() => [coverBreak(breakLabel)], [breakLabel]);
  return (
    <MarkdownEditor
      value={shown}
      onChange={onChange}
      onBlur={onBlur}
      label={label}
      placeholder={hint}
      keys={KEYS}
      highlight={HIGHLIGHT}
      extensions={extensions}
      className="notes-editor"
    />
  );
}
