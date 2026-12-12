import { HighlightStyle, StreamLanguage, type StringStream, syntaxHighlighting } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'

/**
 * Highlighting for the zoning-rules language. Only colours: every error comes
 * from the engine's own parser and checker, so there is one source of truth.
 */

export const KEYWORDS = new Set([
  'rule',
  'hard',
  'soft',
  'weight',
  'every',
  'no',
  'at',
  'least',
  'of',
  'where',
  'must',
  'may',
  'reach',
  'within',
  'by',
  'any',
  'mode',
  'have',
  'and',
  'or',
  'not',
])

export const VALUES = new Set([
  'residential',
  'commercial',
  'industrial',
  'park',
  'arterial',
  'collector',
  'local',
  'bus',
  'tram',
  'hospital',
  'school',
  'fire_station',
  'walk',
  'car',
  'transit',
  'true',
  'false',
])

export const SUBJECTS = new Set([
  'zone',
  'zones',
  'road',
  'roads',
  'hub',
  'hubs',
  'line',
  'lines',
  'stop',
  'stops',
  'facility',
  'facilities',
  'residents',
  'jobs',
])

const UNITS = new Set(['s', 'sec', 'secs', 'second', 'seconds', 'min', 'mins', 'minute', 'minutes', 'h', 'hr', 'hour', 'hours'])

interface State {
  /** The previous word was `rule`, so this one is a rule's name. */
  naming: boolean
  /** The previous token was a number, so a unit may follow. */
  afterNumber: boolean
}

const rules = StreamLanguage.define<State>({
  name: 'cityplanner-rules',
  startState: () => ({ naming: false, afterNumber: false }),
  token(stream: StringStream, state: State) {
    if (stream.eatSpace()) return null
    if (stream.peek() === '#') {
      stream.skipToEnd()
      return 'comment'
    }
    const afterNumber = state.afterNumber
    state.afterNumber = false
    if (stream.match(/^\d+(\.\d+)?/)) {
      state.afterNumber = true
      return 'number'
    }
    if (stream.match(/^"[^"\n]*"?/)) return 'string'
    const word = stream.match(/^[A-Za-z_][A-Za-z0-9_]*/)
    if (word && Array.isArray(word)) {
      const w = word[0].toLowerCase()
      if (state.naming) {
        state.naming = false
        return 'variableName.definition'
      }
      if (w === 'rule') state.naming = true
      if (afterNumber && UNITS.has(w)) return 'unit'
      if (KEYWORDS.has(w)) return 'keyword'
      if (SUBJECTS.has(w)) return 'typeName'
      if (VALUES.has(w)) return 'atom'
      return 'propertyName'
    }
    if (stream.match(/^(<=|>=|!=|==|[<>=+\-*/%()])/)) return 'operator'
    stream.next()
    return 'invalid'
  },
  languageData: { commentTokens: { line: '#' } },
})

const style = HighlightStyle.define([
  { tag: t.keyword, color: 'var(--code-keyword)', fontWeight: '600' },
  { tag: t.definition(t.variableName), color: 'var(--ink)', fontWeight: '700' },
  { tag: t.typeName, color: 'var(--code-subject)', fontWeight: '600' },
  { tag: t.atom, color: 'var(--code-value)' },
  { tag: [t.number, t.unit], color: 'var(--code-number)' },
  { tag: t.string, color: 'var(--code-string)' },
  { tag: t.comment, color: 'var(--graphite)', fontStyle: 'italic' },
  { tag: t.propertyName, color: 'var(--ink)' },
  { tag: t.operator, color: 'var(--graphite)' },
  { tag: t.invalid, color: 'var(--status-critical)' },
])

export const rulesLanguage = [rules, syntaxHighlighting(style)]
