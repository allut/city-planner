import { defaultKeymap, history, historyKeymap } from '@codemirror/commands'
import { type Diagnostic as CmDiagnostic, lintGutter, setDiagnostics } from '@codemirror/lint'
import { EditorState } from '@codemirror/state'
import { EditorView, keymap, lineNumbers } from '@codemirror/view'
import { useEffect, useRef } from 'react'
import type { Diagnostic } from '../api/generated/engine-types'
import { rulesLanguage } from './language'
import styles from './Rules.module.css'

/** Quiet time after the last keystroke before the rules are checked. */
export const CHECK_DELAY_MS = 300

interface Props {
  /** The text the editor starts with. Later changes to it are ignored. */
  initial: string
  /** Called with the full text once typing pauses. */
  onChange: (source: string) => void
  /** The engine's diagnostics, and the text they were computed for. */
  diagnostics: { source: string; items: Diagnostic[] } | null
}

function toCodeMirror(items: Diagnostic[], length: number): CmDiagnostic[] {
  return items.map((d) => {
    const from = Math.min(d.range.from, length)
    return {
      from,
      to: Math.min(Math.max(d.range.to, from), length),
      severity: d.level,
      message: d.help ? `${d.message}. ${d.help.charAt(0).toUpperCase()}${d.help.slice(1)}` : d.message,
      source: 'rules',
    }
  })
}

/** A code editor for rule files, with the engine's problems shown inline. */
export function RuleEditor({ initial, onChange, diagnostics }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const view = useRef<EditorView | null>(null)
  const changed = useRef(onChange)
  useEffect(() => {
    changed.current = onChange
  }, [onChange])

  useEffect(() => {
    if (!host.current) return
    let timer: ReturnType<typeof setTimeout> | undefined
    const editor = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: initial,
        extensions: [
          lineNumbers(),
          history(),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          lintGutter(),
          rulesLanguage,
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({ 'aria-label': 'Rule file', spellcheck: 'false' }),
          EditorView.updateListener.of((update) => {
            if (!update.docChanged) return
            clearTimeout(timer)
            timer = setTimeout(() => changed.current(update.state.doc.toString()), CHECK_DELAY_MS)
          }),
        ],
      }),
    })
    view.current = editor
    return () => {
      clearTimeout(timer)
      editor.destroy()
      view.current = null
    }
    // The editor owns its text after the first render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    const editor = view.current
    if (!editor || !diagnostics) return
    // Positions only fit the text they were computed for; if the text has
    // moved on, the editor keeps mapping the previous set until the next check.
    if (editor.state.doc.toString() !== diagnostics.source) return
    editor.dispatch(setDiagnostics(editor.state, toCodeMirror(diagnostics.items, editor.state.doc.length)))
  }, [diagnostics])

  return <div ref={host} className={styles.editor} data-testid="rule-editor" />
}
