<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import AppSelect from './ui/AppSelect.vue'
import AppSwitch from './ui/AppSwitch.vue'
import AppTooltip from './ui/AppTooltip.vue'
import type { RunningApp, Trigger } from '../lib/model'
import { isMac, isWindows } from '../lib/platform'
import { moveRadio } from '../lib/keys'
import { dayLetters, daysLabel, defaultThreshold, processSuggestions, thresholdLabel, thresholds, triggerId, validProcessName, validSchedule } from '../lib/triggers'

const props = defineProps<{ triggers: Trigger[]; running: string[]; busy: boolean; save: (triggers: Trigger[]) => Promise<boolean>; loadApps: () => Promise<RunningApp[]> }>()
const adding = ref(false)
const kind = ref<'app' | 'process' | 'condition'>(isMac ? 'app' : 'process')
const apps = ref<RunningApp[]>([])
const loadingApps = ref(false)
const appPath = ref('')
const processName = ref('')
const processInput = ref<HTMLInputElement | null>(null)
const addButton = ref<HTMLButtonElement | null>(null)
const form = ref<HTMLFormElement | null>(null)
const list = ref<HTMLUListElement | null>(null)
const appOptions = computed(() => apps.value.filter(app => !props.triggers.some(trigger => trigger.path === app.path)).map(app => ({ value: app.path, label: app.name })))
const suggestions = computed(() => processSuggestions.filter(name => !props.triggers.some(trigger => trigger.kind === 'process' && trigger.name === name)))
const nameError = computed(() => processName.value.trim() && !validProcessName(processName.value) ? 'Type a command name, like ffmpeg.' : null)
const condition = ref<'power' | 'display' | 'schedule' | 'network' | 'cpu' | null>(null)
const conditions = computed(() => ([
  { kind: 'power', name: 'Power adapter', label: 'On power', icon: 'bolt' },
  { kind: 'display', name: 'External display', label: 'External display connected', icon: 'display' },
  { kind: 'schedule', name: 'Schedule', label: 'Schedule', icon: 'clock' },
  { kind: 'network', name: 'Network activity', label: 'Network busy', icon: 'network' },
  { kind: 'cpu', name: 'CPU activity', label: 'CPU busy', icon: 'cpu' },
] as const).filter(option => !(isWindows && option.kind === 'display')).filter(option => option.kind === 'schedule' || !props.triggers.some(trigger => trigger.kind === option.kind)))
const days = ref<number[]>([0, 1, 2, 3, 4])
const start = ref('09:00')
const end = ref('18:00')
const scheduleError = computed(() => validSchedule(days.value, start.value, end.value))
const threshold = ref<number>(defaultThreshold.network)
const activity = computed(() => condition.value === 'network' || condition.value === 'cpu' ? condition.value : null)

function pickCondition(kind: NonNullable<typeof condition.value>): void {
  condition.value = kind
  if (kind === 'network' || kind === 'cpu') threshold.value = defaultThreshold[kind]
}
const canAdd = computed(() => kind.value === 'app' ? Boolean(appPath.value) : kind.value === 'process' ? validProcessName(processName.value) : condition.value === 'schedule' ? !scheduleError.value : condition.value !== null)

function toggleDay(day: number): void {
  days.value = days.value.includes(day) ? days.value.filter(value => value !== day) : [...days.value, day].sort((a, b) => a - b)
}

function status(trigger: Trigger): string {
  if (!trigger.enabled) return 'Off'
  const now = props.running.includes(trigger.id)
  if (trigger.kind === 'schedule') return now ? 'On now' : 'Off now'
  if (trigger.kind === 'power') return now ? 'Plugged in' : 'On battery'
  if (trigger.kind === 'display') return now ? 'Connected' : 'Not connected'
  if (trigger.kind === 'network' || trigger.kind === 'cpu') return now ? 'Busy' : 'Quiet'
  return now ? 'Running' : 'Not running'
}

const dayNames = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
const icons = { app: 'app', process: 'terminal', power: 'bolt', display: 'display', schedule: 'clock', network: 'network', cpu: 'cpu' } as const

function sentence(trigger: Trigger): { strong: string; rest: string } {
  if (trigger.kind === 'network' || trigger.kind === 'cpu') return { strong: trigger.kind === 'network' ? 'Network' : 'CPU', rest: ` above ${thresholdLabel(trigger.kind, trigger.threshold ?? defaultThreshold[trigger.kind])}` }
  if (trigger.kind === 'schedule' && trigger.schedule) return { strong: daysLabel(trigger.schedule.days), rest: ` ${trigger.schedule.start}–${trigger.schedule.end}` }
  if (trigger.kind === 'power') return { strong: 'On power', rest: '' }
  if (trigger.kind === 'display') return { strong: 'External display', rest: ' connected' }
  return { strong: trigger.name, rest: ' is running' }
}

function label(trigger: Trigger): string {
  if (trigger.kind === 'schedule') return `Stay awake ${trigger.name}`
  if (trigger.kind === 'power') return 'Stay awake while on power'
  if (trigger.kind === 'display') return 'Stay awake while an external display is connected'
  if (trigger.kind === 'network' || trigger.kind === 'cpu') return `Stay awake while ${trigger.kind === 'network' ? 'the network' : 'the CPU'} is busy`
  return `Stay awake while ${trigger.name} is running`
}

// Choosing an app hands focus back to the picker; pass it on to Add so the next Enter finishes
// the job. Waiting a task keeps the Enter that chose the app from also pressing Add.
let picked = false
watch(appPath, path => { picked = Boolean(path) })

function passFocus(event: FocusEvent): void {
  const picker = event.target
  if (!(picker instanceof HTMLElement) || picker.getAttribute('role') !== 'combobox') return
  if (event.type === 'focusout') { picked = false; return }
  if (!picked) return
  picked = false
  setTimeout(() => { if (document.activeElement === picker) form.value?.querySelector<HTMLElement>('[type="submit"]')?.focus() })
}

function removeLabel(trigger: Trigger): string {
  if (trigger.kind === 'schedule') return `Remove schedule ${trigger.name}`
  return `Remove ${trigger.kind === 'app' || trigger.kind === 'process' ? trigger.name : trigger.name.toLowerCase()}`
}

async function open(): Promise<void> {
  adding.value = true
  appPath.value = ''
  processName.value = ''
  condition.value = null
  if (!isMac) { kind.value = 'process'; await nextTick(); processInput.value?.focus(); return }
  kind.value = 'app'
  apps.value = []
  loadingApps.value = true
  await nextTick()
  form.value?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]')?.focus()
  try {
    apps.value = await props.loadApps()
  } finally {
    loadingApps.value = false
  }
  if (!apps.value.length && kind.value === 'app') await choose('process')
}

async function choose(next: 'app' | 'process' | 'condition'): Promise<void> {
  kind.value = next
  if (next === 'condition') { const first = conditions.value[0]?.kind; if (first) pickCondition(first); else condition.value = null }
  if (next === 'process') { await nextTick(); processInput.value?.focus() }
}

async function close(): Promise<void> {
  adding.value = false
  await nextTick()
  addButton.value?.focus()
}

async function add(): Promise<void> {
  if (!canAdd.value) return
  const app = apps.value.find(item => item.path === appPath.value)
  const picked = conditions.value.find(option => option.kind === condition.value)
  const schedule = { days: days.value, start: start.value, end: end.value }
  const trigger: Trigger = kind.value === 'condition' && picked?.kind === 'schedule'
    ? { id: triggerId(), kind: 'schedule', name: `${daysLabel(schedule.days)} ${schedule.start}–${schedule.end}`, schedule, enabled: true }
    : kind.value === 'condition' && picked && (picked.kind === 'network' || picked.kind === 'cpu')
    ? { id: triggerId(), kind: picked.kind, name: picked.name, threshold: threshold.value, enabled: true }
    : kind.value === 'condition' && picked
    ? { id: triggerId(), kind: picked.kind, name: picked.name, enabled: true }
    : kind.value === 'app' && app
      ? { id: triggerId(), kind: 'app', name: app.name, path: app.path, enabled: true }
      : { id: triggerId(), kind: 'process', name: processName.value.trim(), enabled: true }
  if (await props.save([...props.triggers, trigger])) await close()
}

function update(id: string, change: Partial<Trigger>): void {
  void props.save(props.triggers.map(trigger => trigger.id === id ? { ...trigger, ...change } : trigger))
}

async function remove(id: string): Promise<void> {
  const index = props.triggers.findIndex(trigger => trigger.id === id)
  const within = list.value?.contains(document.activeElement) ?? false
  if (!await props.save(props.triggers.filter(trigger => trigger.id !== id)) || !within) return
  await nextTick()
  const next = list.value?.querySelectorAll<HTMLElement>('.trigger-remove')[Math.min(index, props.triggers.length - 1)]
  ;(next ?? addButton.value)?.focus()
}
</script>

<template>
  <section class="section triggers-card" aria-labelledby="triggers-label">
    <div class="section-head">
      <h2 id="triggers-label" class="section-label">Stay awake while</h2>
      <button v-if="!adding" ref="addButton" class="text-button" :disabled="busy" @click="open"><AppIcon name="plus" :size="13"/>Add</button>
    </div>
    <div class="group">
      <p v-if="!triggers.length && !adding" class="row row-hint">{{ isMac ? 'An app or command is running, like Xcode or claude.' : 'A program is running, like ffmpeg or claude.' }}</p>
      <ul v-if="triggers.length" ref="list" class="row-list">
        <li v-for="trigger in triggers" :key="trigger.id" class="row trigger-row" :class="{ running: trigger.enabled && running.includes(trigger.id), disabled: !trigger.enabled }">
          <span class="row-icon"><AppIcon :name="icons[trigger.kind]" :size="15"/></span>
          <div class="row-copy">
            <div class="row-title trigger-sentence"><span class="trigger-name" :class="{ mono: trigger.kind === 'process' }">{{ sentence(trigger).strong }}</span><span class="trigger-rest">{{ sentence(trigger).rest }}</span></div>
            <div class="row-hint status trigger-status"><span v-if="trigger.enabled" class="dot" :class="running.includes(trigger.id) ? 'dot-accent' : 'dot-hollow'"/>{{ status(trigger) }}</div>
          </div>
          <AppTooltip text="Remove"><button class="icon-button icon-button-small trigger-remove" :aria-label="removeLabel(trigger)" :disabled="busy" @click="remove(trigger.id)"><AppIcon name="close" :size="13"/></button></AppTooltip>
          <AppSwitch :model-value="trigger.enabled" :aria-label="label(trigger)" :disabled="busy" @update:model-value="update(trigger.id, { enabled: $event })"/>
        </li>
      </ul>
      <form v-if="adding" ref="form" class="trigger-form" @submit.prevent="add" @keydown.esc.stop.prevent="close" @focusin="passFocus" @focusout="passFocus">
        <div class="segmented trigger-kinds" role="radiogroup" aria-label="Trigger type" @keydown="moveRadio">
          <button v-if="isMac" type="button" role="radio" :aria-checked="kind === 'app'" :tabindex="kind === 'app' ? 0 : -1" @click="choose('app')"><AppIcon name="app" :size="14"/>App</button>
          <button type="button" role="radio" :aria-checked="kind === 'process'" :tabindex="kind === 'process' ? 0 : -1" @click="choose('process')"><AppIcon name="terminal" :size="14"/>Command</button>
          <button type="button" role="radio" :aria-checked="kind === 'condition'" :tabindex="kind === 'condition' ? 0 : -1" @click="choose('condition')"><AppIcon name="bolt" :size="14"/>Condition</button>
        </div>
        <template v-if="kind === 'app'">
          <p v-if="loadingApps" class="trigger-loading" role="status"><span class="sr-only">Looking for running apps…</span></p>
          <AppSelect v-else-if="appOptions.length" v-model="appPath" class="trigger-app" label="Running app" placeholder="Choose a running app" :options="appOptions"/>
          <p v-else class="row-hint">No other apps are running. Open the app first, or add its command.</p>
        </template>
        <template v-else-if="kind === 'condition'">
          <div class="condition-list" role="radiogroup" aria-label="Condition" @keydown="moveRadio">
            <button v-for="(option, index) in conditions" :key="option.kind" type="button" role="radio" :tabindex="condition === option.kind || (condition === null && index === 0) ? 0 : -1" class="menu-item condition-option" :aria-checked="condition === option.kind" @click="pickCondition(option.kind)"><AppIcon :name="option.icon" :size="15"/>{{ option.label }}<span v-if="condition === option.kind" class="app-select-indicator"><AppIcon name="check" :size="14"/></span></button>
          </div>
          <template v-if="activity">
            <div class="trigger-field">
              <span id="threshold-label" class="trigger-field-label">Busy above</span>
              <div class="segmented" role="radiogroup" aria-labelledby="threshold-label" @keydown="moveRadio">
                <button v-for="value in thresholds[activity]" :key="value" type="button" role="radio" :tabindex="threshold === value ? 0 : -1" :aria-checked="threshold === value" @click="threshold = value">{{ thresholdLabel(activity, value) }}</button>
              </div>
            </div>
            <p class="row-hint">Stays awake until it’s quiet for 2 minutes.</p>
          </template>
          <template v-if="condition === 'schedule'">
            <div class="day-toggles" role="group" aria-label="Days">
              <button v-for="(letter, day) in dayLetters" :key="day" type="button" class="day-toggle" :aria-pressed="days.includes(day)" :aria-label="dayNames[day]" @click="toggleDay(day)">{{ letter }}</button>
            </div>
            <div class="trigger-field schedule-times">
              <label class="trigger-field-label" for="schedule-start">From</label>
              <input id="schedule-start" v-model="start" class="text-input" type="time" required>
              <label class="trigger-field-label" for="schedule-end">to</label>
              <input id="schedule-end" v-model="end" class="text-input" type="time" required>
            </div>
            <p v-if="scheduleError" class="trigger-error" role="alert">{{ scheduleError }}</p>
            <p v-else-if="end <= start" class="row-hint">Runs overnight into the next day.</p>
          </template>
        </template>
        <template v-else>
          <label class="sr-only" for="process-name">Command name</label>
          <input id="process-name" ref="processInput" v-model="processName" class="text-input mono" placeholder="ffmpeg" autocomplete="off" spellcheck="false" autocapitalize="off" maxlength="64" :aria-invalid="Boolean(nameError)" aria-describedby="process-help">
          <p v-if="nameError" class="trigger-error" role="alert">{{ nameError }}</p>
          <div id="process-help" class="trigger-suggestions"><span class="row-hint">Try</span><button v-for="name in suggestions" :key="name" type="button" class="button button-small mono" @click="processName = name">{{ name }}</button></div>
        </template>
        <div class="trigger-actions">
          <button type="button" class="text-button" @click="close">Cancel</button>
          <button type="submit" class="button button-small" :disabled="busy || !canAdd">Add</button>
        </div>
      </form>
    </div>
  </section>
</template>
