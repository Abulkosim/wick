<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch, watchEffect } from 'vue'
import { z } from 'zod'
import { TooltipProvider } from 'reka-ui'
import AppIcon from './components/AppIcon.vue'
import AppSwitch from './components/ui/AppSwitch.vue'
import AppTooltip from './components/ui/AppTooltip.vue'
import DurationPicker from './components/DurationPicker.vue'
import SettingsPanel from './components/SettingsPanel.vue'
import TriggersCard from './components/TriggersCard.vue'
import OthersCard from './components/OthersCard.vue'
import HistoryCard from './components/HistoryCard.vue'
import AgentsCard from './components/AgentsCard.vue'
import { agentPause, agentSpoken } from './lib/agents'
import { hasHistory } from './lib/history'
import { othersSummary } from './lib/others'
import StatusCandle from './components/StatusCandle.vue'
import { useWick } from './lib/wick'
import { useUpdater } from './lib/updater'
import { createDemoUpdateState } from './lib/demo'
import { activePreset, announcement, detail, fraction, shortDuration, title } from './lib/session'
import type { StartRequest } from './lib/model'
import { footerNote } from './lib/power'
import { device, isMac, platform } from './lib/platform'
import { isTyping, keyAction } from './lib/keys'
import { shortcutKeys } from './lib/shortcut'

const { state, loading, pending, message, now, demo, desktop, startSession, stopSession, extendSession, resumeTriggers, saveTriggers, runningApps, setDisplay, saveSettings, resetStore, clearHistory, agentConnections, connectAgent, disconnectAgent, hideWindow } = useWick()
const query = new URLSearchParams(location.search)
const updater = useUpdater({ demo, desktop, initial: demo ? createDemoUpdateState(query.get('state')) : undefined })
const placementSchema = z.object({ revision: z.number().int().nonnegative(), arrowX: z.number().finite().nullable(), framed: z.boolean().default(false), shortcuts: z.boolean().default(true) })
const placement = ref<z.infer<typeof placementSchema>>({ revision: 0, arrowX: null, framed: demo && query.get('framed') === '1', shortcuts: !(demo && query.get('wayland') === '1') })
const viewportWidth = ref(window.innerWidth)
const media = window.matchMedia('(prefers-color-scheme: dark)')
const systemDark = ref(media.matches)
const dark = computed(() => state.value.settings.theme === 'dark' || (state.value.settings.theme === 'system' && systemDark.value))
const page = ref<'overview' | 'settings'>(query.get('page') === 'settings' ? 'settings' : 'overview')
const startRequest = computed<StartRequest>(() => state.value.settings.startMinutes === null ? { mode: 'indefinite' } : { mode: 'for', minutes: state.value.settings.startMinutes })
const startHint = computed(() => state.value.settings.startMinutes === null ? 'Keep awake until you stop it' : `Keep awake for ${shortDuration(state.value.settings.startMinutes * 60_000)}`)
const busy = computed(() => pending.value !== null || loading.value)
const on = computed(() => state.value.session.mode !== 'off')
const heldBy = computed(() => state.value.heldBy)
const agentsHolding = computed(() => !on.value && heldBy.value !== null && state.value.heldByAgents)
const held = computed(() => !on.value && heldBy.value !== null)
const timed = computed(() => state.value.session.mode === 'for' || state.value.session.mode === 'until')
const statusTitle = computed(() => title(state.value.session, now.value, heldBy.value))
const statusDetail = computed(() => state.value.pausedByLock && (on.value || held.value) ? 'Paused while the screen is locked' : state.value.session.mode === 'off' && !held.value && state.value.notice ? state.value.notice : !on.value && !held.value && !state.value.pausedBy && state.value.others.length ? othersSummary(state.value.others) ?? '' : detail(state.value.session, now.value, state.value.settings.keepDisplayOn, heldBy.value, state.value.pausedBy))
const spoken = computed(() => announcement(state.value.session, { heldBy: agentsHolding.value && heldBy.value ? agentSpoken(heldBy.value, state.value.agents) : state.value.heldBy, pausedBy: state.value.pausedBy, notice: state.value.notice, lockPaused: state.value.pausedByLock }))
const footer = computed(() => footerNote(state.value.power, state.value.lidSleeps, on.value || held.value))
const ringFraction = computed(() => fraction(state.value.session, now.value))
const extendedSession = ref<number | null>(null)
const active = computed(() => activePreset(state.value.session, 'startedAt' in state.value.session && state.value.session.startedAt === extendedSession.value))
const globalKeys = computed(() => placement.value.shortcuts && state.value.settings.shortcut ? shortcutKeys(state.value.settings.shortcut) : undefined)
const commandKey = isMac ? '⌘' : 'Ctrl'
const scrolled = ref(false)

function extend(minutes: number): void {
  if ('startedAt' in state.value.session) extendedSession.value = state.value.session.startedAt
  void extendSession(minutes)
}
const arrowStyle = computed(() => {
  const x = placement.value.arrowX
  if (!desktop || demo || !isMac || x === null || x < 26 || x > viewportWidth.value - 26) return undefined
  return { left: `${x - 6}px` }
})
const shell = ref<HTMLElement | null>(null)
const popover = ref<HTMLElement | null>(null)
const scroller = ref<HTMLElement | null>(null)
const fullHeight = 720
let fitHeight = 0
let fitFrame = 0
let fitObserver: ResizeObserver | undefined
let stopPlacement: (() => void) | undefined
let stopSettings: (() => void) | undefined
let destroyed = false

watchEffect(() => {
  document.documentElement.dataset.theme = dark.value ? 'dark' : 'light'
  document.documentElement.style.colorScheme = dark.value ? 'dark' : 'light'
  document.documentElement.dataset.platform = platform
  document.documentElement.dataset.framed = placement.value.framed ? 'true' : 'false'
})

function measureFit(): void {
  fitFrame = 0
  if (!shell.value || !popover.value) return
  const style = getComputedStyle(shell.value)
  const body = scroller.value
  const content = body ? popover.value.offsetHeight - body.clientHeight + body.scrollHeight : popover.value.scrollHeight
  const height = page.value === 'settings' ? fullHeight : Math.min(fullHeight, Math.ceil(parseFloat(style.paddingTop) + parseFloat(style.paddingBottom) + content))
  if (height === fitHeight) return
  fitHeight = height
  if (desktop && !demo) window.__TAURI__?.core.invoke('fit_popover', { height }).catch(() => {})
}

function scheduleFit(): void {
  if (!fitFrame) fitFrame = requestAnimationFrame(measureFit)
}

function observeFit(): void {
  if (fitObserver) {
    fitObserver.disconnect()
    for (const element of [popover.value, scroller.value, ...(scroller.value?.children ?? [])]) if (element) fitObserver.observe(element)
  }
  scheduleFit()
}

async function quit(): Promise<void> {
  if (desktop && !demo) await window.__TAURI__?.core.invoke('quit').catch(() => {})
}

function onKeydown(event: KeyboardEvent): void {
  if (event.defaultPrevented) return
  if (event.key === 'Escape') {
    if (page.value === 'settings') page.value = 'overview'
    else void hideWindow()
  }
  if ((event.metaKey || event.ctrlKey) && event.key === ',') { event.preventDefault(); page.value = 'settings' }
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'q') { event.preventDefault(); void quit() }
  if (page.value !== 'overview' || busy.value || document.querySelector('[role="listbox"]')) return
  const action = keyAction(event, isTyping(event.target))
  if (!action) return
  event.preventDefault()
  if (action.kind === 'start') void startSession(action.request)
  else if (action.kind === 'extend') { if (timed.value) extend(action.minutes) }
  else if (on.value || held.value) void stopSession()
  else void startSession(startRequest.value)
}

function acceptPlacement(payload: unknown): void {
  const result = placementSchema.safeParse(payload)
  if (!result.success) placement.value = { ...placement.value, arrowX: null }
  else if (result.data.revision >= placement.value.revision) placement.value = result.data
}

function syncSystemTheme(event: MediaQueryListEvent): void { systemDark.value = event.matches }
function syncViewportWidth(): void { viewportWidth.value = window.innerWidth }
function syncScrolled(): void { scrolled.value = (scroller.value?.scrollTop ?? 0) > 0 }

watch([state, message, page], () => { void nextTick(() => { observeFit(); syncScrolled() }) }, { deep: true })

onMounted(async () => {
  media.addEventListener('change', syncSystemTheme)
  window.addEventListener('keydown', onKeydown)
  window.addEventListener('resize', syncViewportWidth)
  if (typeof ResizeObserver === 'function') {
    fitObserver = new ResizeObserver(scheduleFit)
  }
  observeFit()
  if (!desktop || demo) return
  const tauri = window.__TAURI__!
  tauri.event.listen('open_settings', () => { page.value = 'settings' }).then(unlisten => { if (destroyed) unlisten(); else stopSettings = unlisten }).catch(() => {})
  try {
    const unlisten = await tauri.event.listen('popover_placement_changed', event => acceptPlacement(event.payload))
    if (destroyed) unlisten()
    else stopPlacement = unlisten
    acceptPlacement(await tauri.core.invoke('get_popover_placement'))
  } catch { }
})

onUnmounted(() => {
  destroyed = true
  fitObserver?.disconnect()
  cancelAnimationFrame(fitFrame)
  stopPlacement?.()
  stopSettings?.()
  media.removeEventListener('change', syncSystemTheme)
  window.removeEventListener('keydown', onKeydown)
  window.removeEventListener('resize', syncViewportWidth)
})
</script>

<template>
  <TooltipProvider :delay-duration="500">
  <div :class="desktop && !demo ? 'desktop-stage' : 'preview-stage'">
    <div ref="shell" class="app-shell" :class="{ 'fit-content': page === 'overview' }">
      <div class="popover-arrow" :style="arrowStyle" aria-hidden="true"/>
      <div ref="popover" class="popover" :class="{ 'has-footer': page === 'overview' }">
        <template v-if="page === 'overview'">
        <header class="hero" :class="{ 'is-timed': timed, 'is-scrolled': scrolled }">
          <StatusCandle :fraction="ringFraction" :on="on" :held="held" :paused="state.pausedByLock"/>
          <p class="sr-only" role="status" aria-live="polite">{{ spoken }}</p>
          <div class="hero-copy">
            <h1 class="hero-title">{{ statusTitle }}</h1>
            <p class="hero-detail" :class="{ 'is-notice': !on && !held && state.notice }">{{ statusDetail }}<template v-if="!on && !held && state.pausedBy"> · <button class="hero-link" :disabled="busy" @click="resumeTriggers">Resume</button></template><template v-if="timed && !state.pausedByLock"> · <AppTooltip text="Extend this session" :keys="['+']"><button class="hero-link" aria-keyshortcuts="+" :disabled="busy" @click="extend(15)">Add 15 min</button></AppTooltip></template></p>
          </div>
          <AppTooltip v-if="held" :text="agentsHolding ? `Let it sleep until ${agentPause(state.agents)}` : 'Pause this trigger until it ends'"><button class="button hero-action" aria-keyshortcuts="S" :disabled="busy" @click="stopSession">Stop</button></AppTooltip>
          <AppTooltip v-else-if="on" :text="`Let your ${device} sleep`" :keys="globalKeys"><button class="button hero-action" aria-keyshortcuts="S" :disabled="busy" @click="stopSession">Stop</button></AppTooltip>
          <AppTooltip v-else :text="startHint" :keys="globalKeys"><button class="button button-primary hero-action" aria-keyshortcuts="S" :disabled="busy" @click="startSession(startRequest)">Start<kbd class="kbd" aria-hidden="true">S</kbd></button></AppTooltip>
          <div class="time-left" aria-hidden="true"><span v-if="timed" :style="{ width: `${ringFraction * 100}%` }"/></div>
        </header>
        <main ref="scroller" class="popover-body scroll overview" @scroll.passive="syncScrolled">
          <div v-if="state.recovery" class="banner note" role="alert"><AppIcon name="alert" :size="14"/><p class="note-copy"><strong>Settings could not be read.</strong> Wick is using defaults.</p><button class="text-button" @click="page = 'settings'">Review in Settings</button></div>
          <div v-if="state.error" class="banner note note-danger" role="alert"><AppIcon name="alert" :size="14"/><p class="note-copy"><strong>Could not keep your {{ device }} awake.</strong> {{ state.error }}</p></div>
          <section class="section" aria-labelledby="duration-label">
            <div class="section-head"><h2 id="duration-label" class="section-label">Keep awake for</h2></div>
            <DurationPicker :active="active" :busy="busy" @start="startSession"/>
          </section>
          <AgentsCard v-if="state.agents.length" :agents="state.agents" :now="now" :enabled="state.settings.agents.enabled" :busy="busy" @enable="saveSettings({ ...state.settings, agents: { enabled: true } })"/>
          <OthersCard v-if="state.others.length" :others="state.others" :also="on || held"/>
          <TriggersCard :triggers="state.triggers" :running="state.running" :busy="busy" :save="saveTriggers" :load-apps="runningApps"/>
          <div class="group">
            <div class="row display-row">
              <div class="row-copy">
                <label class="row-title" for="keep-display">Keep display on</label>
                <p class="row-hint">The screen won’t dim or lock.</p>
              </div>
              <AppSwitch id="keep-display" :model-value="state.settings.keepDisplayOn" :disabled="busy" @update:model-value="setDisplay"/>
            </div>
          </div>
          <HistoryCard v-if="state.settings.keepHistory && hasHistory(state.history)" :days="state.history"/>
        </main>
        <footer class="popover-footer app-footer">
          <span class="status footer-note"><template v-if="footer"><AppIcon :name="footer.icon" :size="14"/><span class="footer-text">{{ footer.text }}</span></template></span>
          <AppTooltip :text="updater.available.value ? 'Settings · update available' : 'Settings'" :keys="[commandKey, ',']"><button class="icon-button settings-button" :aria-label="updater.available.value ? 'Settings, update available' : 'Open settings'" aria-keyshortcuts="Control+, Meta+," @click="page = 'settings'"><AppIcon name="settings" :size="16"/><span v-if="updater.available.value" class="update-dot" aria-hidden="true"/></button></AppTooltip>
          <AppTooltip text="Quit Wick" :keys="[commandKey, 'Q']"><button class="icon-button" aria-label="Quit Wick" aria-keyshortcuts="Control+Q Meta+Q" @click="quit"><AppIcon name="power" :size="16"/></button></AppTooltip>
        </footer>
        </template>
        <SettingsPanel v-else :update-state="updater.state.value" :update-busy="updater.busy.value" :demo="demo" :settings="state.settings" :power="state.power" :recovered="state.recovered" :recovery="state.recovery" :busy="busy" :save="saveSettings" :reset="resetStore" :shortcuts="placement.shortcuts" :clear-history="clearHistory" :agent-bridge="{ list: agentConnections, connect: connectAgent, disconnect: disconnectAgent }" :history="state.history" @back="page = 'overview'" @check-update="updater.check" @install-update="updater.install"/>
        <Transition name="toast"><div v-if="message" class="toast toast-message" :class="{ 'toast-error': message.kind === 'error' }" :role="message.kind === 'error' ? 'alert' : 'status'"><AppIcon :name="message.kind === 'error' ? 'alert' : 'check'" :size="14"/><span>{{ message.text }}</span><button class="icon-button icon-button-small" aria-label="Dismiss message" @click="message = null"><AppIcon name="close" :size="13"/></button></div></Transition>
      </div>
    </div>
    <p v-if="demo" class="preview-ribbon">Interface preview · Sample data</p>
  </div>
  </TooltipProvider>
</template>
