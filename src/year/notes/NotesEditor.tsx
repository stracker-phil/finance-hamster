import { useEffect, useMemo, useRef } from "react";
import { defaultKeymap, history, historyKeymap, indentLess, indentMore } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, indentUnit, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { Annotation, EditorState, Transaction, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, keymap, placeholder, type Command, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { taskBox, textChange, toggleTask, toggleUnderline, toggleWrap, type Edit } from "./markdown";

/** The syntax stays visible and dimmed; headings, emphasis, code and links are styled. */
const highlight = HighlightStyle.define([
  { tag: tags.heading1, fontWeight: "700", fontSize: "1.3em" },
  { tag: tags.heading2, fontWeight: "700", fontSize: "1.15em" },
  { tag: tags.heading, fontWeight: "700" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.monospace, fontFamily: "var(--font-mono)", backgroundColor: "var(--fill-subtle)", borderRadius: "3px" },
  { tag: [tags.link, tags.url], color: "var(--accent-text)" },
  { tag: [tags.processingInstruction, tags.angleBracket, tags.tagName], color: "var(--text-tertiary)" },
]);

/** Text the page puts in (saved elsewhere, or undone); it isn't reported back as an edit. */
const external = Annotation.define<boolean>();

function editCommand(compute: (text: string, from: number, to: number) => Edit): Command {
  return (view) => {
    const { from, to } = view.state.selection.main;
    const edit = compute(view.state.doc.toString(), from, to);
    view.dispatch({
      changes: { from: edit.from, to: edit.to, insert: edit.text },
      selection: { anchor: edit.select[0], head: edit.select[1] },
      scrollIntoView: true,
      userEvent: "input.format",
    });
    return true;
  };
}

const formatKeymap = keymap.of([
  { key: "Mod-b", run: editCommand((text, from, to) => toggleWrap(text, from, to, "**")) },
  { key: "Mod-i", run: editCommand((text, from, to) => toggleWrap(text, from, to, "*")) },
  { key: "Mod-u", run: editCommand(toggleUnderline) },
  { key: "Mod-l", run: editCommand(toggleTask) },
  { key: "Tab", run: indentMore, shift: indentLess },
]);

const clickableTasks = EditorView.domEventHandlers({
  mousedown(event, view) {
    const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
    if (pos === null) return false;
    const line = view.state.doc.lineAt(pos);
    const box = taskBox(line.text);
    if (!box || pos < line.from + box.from || pos > line.from + box.to) return false;
    const ticked = line.text[box.from + 1] !== " ";
    view.dispatch({ changes: { from: line.from + box.from + 1, to: line.from + box.from + 2, insert: ticked ? " " : "x" }, userEvent: "input.task" });
    event.preventDefault();
    return true;
  },
});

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

const BASE_EXTENSIONS: Extension[] = [
  history(),
  formatKeymap,
  keymap.of([...defaultKeymap, ...historyKeymap]),
  markdown({ base: markdownLanguage }),
  syntaxHighlighting(highlight),
  clickableTasks,
  indentUnit.of("    "),
  EditorState.tabSize.of(4),
  EditorView.lineWrapping,
];

/** CodeMirror with Markdown. An `outside` text replaces only the differing span, so the cursor and the editor's
 *  undo history survive. */
interface Props {
  initial: string;
  outside?: string;
  label: string;
  hint: string;
  /** Names the split at the first rule. */
  breakLabel: string;
  onChange: (value: string) => void;
  onBlur: () => void;
}

export function NotesEditor({ initial, outside, label, hint, breakLabel, onChange, onBlur }: Props) {
  const parent = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const latest = useRef({ initial, onChange, onBlur });
  useEffect(() => {
    latest.current = { initial, onChange, onBlur };
  });
  const extensions = useMemo<Extension[]>(
    () => [
      ...BASE_EXTENSIONS,
      EditorView.contentAttributes.of({ "aria-label": label, spellcheck: "true" }),
      placeholder(hint),
      coverBreak(breakLabel),
      EditorView.updateListener.of((update) => {
        if (update.docChanged && !update.transactions.some((tr) => tr.annotation(external))) {
          latest.current.onChange(update.state.doc.toString());
        }
        if (update.focusChanged && !update.view.hasFocus) latest.current.onBlur();
      }),
    ],
    [label, hint, breakLabel],
  );
  useEffect(() => {
    if (!parent.current) return;
    const editor = new EditorView({ parent: parent.current, state: EditorState.create({ doc: latest.current.initial, extensions }) });
    view.current = editor;
    return () => {
      editor.destroy();
      view.current = null;
    };
  }, [extensions]);
  useEffect(() => {
    const editor = view.current;
    if (!editor || outside === undefined) return;
    const change = textChange(editor.state.doc.toString(), outside);
    if (change) editor.dispatch({ changes: change, annotations: [external.of(true), Transaction.addToHistory.of(false)] });
  }, [outside]);
  return <div ref={parent} className="notes-editor" />;
}
