<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import AppTooltip from './ui/AppTooltip.vue'
import type { StartRequest } from '../lib/model'
import { customMinutes, parseClock, presets, shortDuration, start } from '../lib/session'

defineProps<{ active: string | null; busy: boolean }>()
const emit = defineEmits<{ start: [request: StartRequest] }>()
const columns = 3
const hints: Record<string, string> = { '15m': 'Keep awake for 15 minutes', '1h': 'Keep awake for 1 hour', '2h': 'Keep awake for 2 hours' }
const editor = ref<'until' | 'custom' | null>(null)
const untilValue = ref('')
const hours = ref<number | ''>(1)
const minutes = ref<number | ''>(30)
const clock = ref(Date.now())
const untilInput = ref<HTMLInputElement | null>(null)
const untilButton = ref<HTMLButtonElement | null>(null)
const customButton = ref<HTMLButtonElement | null>(null)
const hoursInput = ref<HTMLInputElement | null>(null)
const untilTime = computed(() => parseClock(untilValue.value))
const untilLength = computed(() => {
  if (!untilTime.value) return ''
  const session = start({ mode: 'until', ...untilTime.value }, clock.value)
  return session.mode === 'until' ? shortDuration(session.endsAt - clock.value) : ''
})
const custom = computed(() => customMinutes(Number(hours.value), Number(minutes.value)))
const customError = computed(() => {
  if (custom.value || hours.value === '' || minutes.value === '') return null
  const total = Number(hours.value) * 60 + Number(minutes.value)
  if (!Number.isInteger(total) || Number(hours.value) < 0 || Number(minutes.value) < 0) return 'Use whole hours and minutes.'
  return total < 1 ? 'Enter at least 1 minute.' : 'The longest session is 7 days.'
})
let ticking: number | undefined

watch(editor, kind => {
  window.clearInterval(ticking)
  clock.value = Date.now()
  ticking = kind === 'until' ? window.setInterval(() => { clock.value = Date.now() }, 15_000) : undefined
})
onUnmounted(() => window.clearInterval(ticking))

function defaultUntil(): string {
  const date = new Date(Date.now() + 60 * 60_000)
  date.setMinutes(date.getMinutes() < 30 ? 30 : 60, 0, 0)
  return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`
}

async function open(kind: 'until' | 'custom'): Promise<void> {
  editor.value = editor.value === kind ? null : kind
  if (editor.value === 'until') untilValue.value = defaultUntil()
  await nextTick()
  if (editor.value === 'until') untilInput.value?.focus()
  if (editor.value === 'custom') hoursInput.value?.select()
}

async function closeEditor(): Promise<void> {
  const from = editor.value
  editor.value = null
  await nextTick()
  ;(from === 'until' ? untilButton : customButton).value?.focus()
}

function choose(request: StartRequest): void {
  editor.value = null
  emit('start', request)
}

function submitUntil(): void {
  if (untilTime.value) choose({ mode: 'until', ...untilTime.value })
}

function submitCustom(): void {
  if (custom.value) choose({ mode: 'for', minutes: custom.value })
}

function moveCell(event: KeyboardEvent): void {
  const step = ({ ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns } as Record<string, number>)[event.key]
  if (!step || !(event.currentTarget instanceof HTMLElement)) return
  const cells = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button')]
  const from = cells.findIndex(cell => cell === document.activeElement)
  const next = cells[from + step]
  if (from < 0 || !next || next.disabled) return
  if (Math.abs(step) === 1 && Math.floor(from / columns) !== Math.floor((from + step) / columns)) return
  event.preventDefault()
  next.focus()
}
</script>

<template>
  <div class="group keypad">
    <div class="keypad-grid" role="group" aria-label="Keep awake for" @keydown="moveCell">
      <AppTooltip v-for="(preset, index) in presets" :key="preset.id" :text="hints[preset.id] ?? ''" :keys="[String(index + 1)]">
        <button class="duration-option" :aria-pressed="active === preset.id" :aria-keyshortcuts="String(index + 1)" :disabled="busy" @click="choose(preset.request)">{{ preset.label }}</button>
      </AppTooltip>
      <button ref="untilButton" class="duration-option" :aria-pressed="active === 'until'" :aria-expanded="editor === 'until'" aria-controls="duration-editor" :disabled="busy" @click="open('until')">Until…</button>
      <button ref="customButton" class="duration-option" :aria-pressed="active === 'custom'" :aria-expanded="editor === 'custom'" aria-controls="duration-editor" :disabled="busy" @click="open('custom')">Custom…</button>
      <AppTooltip text="Keep awake until you stop it" :keys="['0']">
        <button class="duration-option" :aria-pressed="active === 'indefinite'" aria-keyshortcuts="0" :disabled="busy" @click="choose({ mode: 'indefinite' })">Indefinitely</button>
      </AppTooltip>
    </div>
    <form v-if="editor === 'until'" id="duration-editor" class="keypad-editor" @submit.prevent="submitUntil" @keydown.esc.stop.prevent="closeEditor">
      <label class="keypad-label" for="until-time">Until</label>
      <input id="until-time" ref="untilInput" v-model="untilValue" class="text-input keypad-time" type="time" required :aria-invalid="!untilTime" aria-describedby="until-length">
      <span id="until-length" class="keypad-note">{{ untilLength }}</span>
      <span class="keypad-actions">
        <button class="text-button" type="button" @click="closeEditor">Cancel</button>
        <button class="button button-small" type="submit" :disabled="busy || !untilTime">Start</button>
      </span>
    </form>
    <form v-else-if="editor === 'custom'" id="duration-editor" class="keypad-editor" @submit.prevent="submitCustom" @keydown.esc.stop.prevent="closeEditor">
      <span class="keypad-label" aria-hidden="true">For</span>
      <span class="keypad-field">
        <label class="sr-only" for="custom-hours">Hours</label>
        <input id="custom-hours" ref="hoursInput" v-model.number="hours" class="text-input keypad-number" type="number" min="0" max="168" inputmode="numeric" :aria-invalid="!custom" aria-describedby="custom-error">
        <span class="keypad-unit" aria-hidden="true">h</span>
      </span>
      <span class="keypad-field">
        <label class="sr-only" for="custom-minutes">Minutes</label>
        <input id="custom-minutes" v-model.number="minutes" class="text-input keypad-number" type="number" min="0" max="59" step="5" inputmode="numeric" :aria-invalid="!custom" aria-describedby="custom-error">
        <span class="keypad-unit" aria-hidden="true">m</span>
      </span>
      <span class="keypad-actions">
        <button class="text-button" type="button" @click="closeEditor">Cancel</button>
        <button class="button button-small" type="submit" :disabled="busy || !custom">Start</button>
      </span>
      <p id="custom-error" class="keypad-error" aria-live="polite">{{ customError }}</p>
    </form>
  </div>
</template>
