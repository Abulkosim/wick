<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Day, Power, Settings } from '../lib/model'
import { hasHistory, minutesText, totalMinutes } from '../lib/history'
import { hasBattery } from '../lib/power'
import { device, isMac, isWindows } from '../lib/platform'
import { shortDuration } from '../lib/session'
import AppIcon from './AppIcon.vue'
import AppSelect from './ui/AppSelect.vue'
import AppSwitch from './ui/AppSwitch.vue'
import AppTooltip from './ui/AppTooltip.vue'
import ShortcutField from './ShortcutField.vue'
import UpdateSettings from './settings/UpdateSettings.vue'
import AgentSettings, { type AgentBridge } from './settings/AgentSettings.vue'
import type { UpdateState } from '../lib/updater'

const props = defineProps<{ updateState: UpdateState; updateBusy: boolean; demo: boolean; settings: Settings; power: Power; recovered: string[]; recovery: string | null; busy: boolean; save: (settings: Settings) => Promise<boolean>; reset: () => Promise<boolean>; clearHistory: () => Promise<boolean>; history: Day[]; shortcuts?: boolean; agentBridge: AgentBridge }>()
defineEmits<{ back: []; checkUpdate: []; installUpdate: [] }>()

const themes: { id: Settings['theme']; label: string; icon: 'system' | 'sun' | 'moon' }[] = [
  { id: 'system', label: 'System', icon: 'system' },
  { id: 'light', label: 'Light', icon: 'sun' },
  { id: 'dark', label: 'Dark', icon: 'moon' },
]
const startOptions = computed(() => {
  const minutes = [15, 60, 120, ...(props.settings.startMinutes && ![15, 60, 120].includes(props.settings.startMinutes) ? [props.settings.startMinutes] : [])].sort((a, b) => a - b)
  return [
    { value: 'indefinite', label: 'Until stopped' },
    ...minutes.map(value => ({ value: String(value), label: value === 15 ? '15 minutes' : value === 60 ? '1 hour' : value === 120 ? '2 hours' : shortDuration(value * 60_000) })),
  ]
})
const thresholds = [10, 20, 30, 50]
const clickOptions: { value: Settings['iconClick']; label: string }[] = [
  { value: 'open', label: 'Shows Wick' },
  { value: 'toggle', label: 'Starts or stops' },
]
const rejectedShortcut = ref<string | null>(null)

function patch(change: Partial<Settings>): void {
  void props.save({ ...props.settings, ...change })
}

function setStart(value: string): void {
  patch({ startMinutes: value === 'indefinite' ? null : Number(value) })
}

function setClick(value: string): void {
  if (value === 'open' || value === 'toggle') patch({ iconClick: value })
}

async function setShortcut(shortcut: string | null): Promise<void> {
  rejectedShortcut.value = null
  const saved = await props.save({ ...props.settings, shortcut })
  if (!saved && shortcut) rejectedShortcut.value = shortcut
}
</script>

<template>
  <div class="settings-view">
    <header class="popover-header settings-header">
      <AppTooltip text="Back" :keys="['Esc']"><button class="icon-button" aria-label="Back to overview" @click="$emit('back')"><AppIcon name="back" :size="16"/></button></AppTooltip>
      <h1 class="popover-title">Settings</h1>
      <span class="spacer"/>
      <span class="settings-autosave" :class="{ 'is-warning': recovery }">{{ recovery ? 'Not saving' : 'Saves automatically' }}</span>
    </header>
    <div class="settings-content scroll">
      <div v-if="recovery" class="banner" role="alert">
        <AppIcon name="alert" :size="14"/>
        <div class="banner-copy">
          <p><strong>Settings could not be read.</strong> Wick is using defaults and won’t save until you reset.</p>
          <p>{{ recovery }}</p>
          <button class="button button-small" :disabled="busy" @click="reset">Back up and reset</button>
        </div>
      </div>
      <div v-else-if="recovered.length" class="banner" role="status">
        <AppIcon name="alert" :size="14"/>
        <p class="banner-copy">{{ recovered.join(' ') }} A backup is kept next to the settings file.</p>
      </div>

      <section class="section" aria-labelledby="general-title">
        <div class="section-head"><h2 id="general-title" class="section-label">General</h2></div>
        <div class="group">
          <div class="row settings-row">
            <div class="row-copy"><label class="row-title" for="start-duration">Start keeps awake</label><p class="row-hint">What Start begins.</p></div>
            <AppSelect id="start-duration" :model-value="settings.startMinutes === null ? 'indefinite' : String(settings.startMinutes)" :options="startOptions" :disabled="busy" @update:model-value="setStart"/>
          </div>
          <div class="row settings-row">
            <div class="row-copy"><label class="row-title" for="icon-click">Clicking the icon</label><p class="row-hint">Right-click shows the menu.</p></div>
            <AppSelect id="icon-click" :model-value="settings.iconClick" :options="clickOptions" :disabled="busy" @update:model-value="setClick"/>
          </div>
          <div v-if="shortcuts === false" class="row settings-row">
            <div class="row-copy"><div class="row-title">Shortcut</div><p class="row-hint">Wayland doesn’t allow global shortcuts. Add one for <code>wick toggle</code> in your desktop’s keyboard settings.</p></div>
          </div>
          <ShortcutField v-else :model-value="settings.shortcut" :rejected="rejectedShortcut" :disabled="busy" @update:model-value="setShortcut"/>
          <div v-if="isMac" class="row settings-row">
            <div class="row-copy"><div id="time-left-label" class="row-title">Show time left in the menu bar</div><p class="row-hint">Beside the candle, for timed sessions.</p></div>
            <AppSwitch aria-labelledby="time-left-label" :model-value="settings.showTimeLeft" :disabled="busy" @update:model-value="patch({ showTimeLeft: $event })"/>
          </div>
          <div v-if="!isWindows" class="row settings-row">
            <div class="row-copy"><div id="pause-locked-label" class="row-title">Pause while the screen is locked</div><p class="row-hint">Lets the {{ device }} sleep until you unlock it.</p></div>
            <AppSwitch aria-labelledby="pause-locked-label" :model-value="settings.pauseWhenLocked" :disabled="busy" @update:model-value="patch({ pauseWhenLocked: $event })"/>
          </div>
          <div class="row settings-row">
            <div class="row-copy"><div id="launch-login-label" class="row-title">Launch at login</div></div>
            <AppSwitch aria-labelledby="launch-login-label" :model-value="settings.launchAtLogin" :disabled="busy" @update:model-value="patch({ launchAtLogin: $event })"/>
          </div>
        </div>
      </section>

      <AgentSettings :enabled="settings.agents.enabled" :settings-busy="busy" :bridge="agentBridge" @enabled="patch({ agents: { enabled: $event } })"/>

      <section v-if="hasBattery(power)" class="section" aria-labelledby="battery-title">
        <div class="section-head"><h2 id="battery-title" class="section-label">Battery</h2></div>
        <div class="group">
          <div class="row settings-row">
            <div class="row-copy"><div id="battery-guard-label" class="row-title">Stop on low battery</div><p class="row-hint">Only while on battery power.</p></div>
            <AppSwitch aria-labelledby="battery-guard-label" :model-value="settings.batteryGuard" :disabled="busy" @update:model-value="patch({ batteryGuard: $event })"/>
          </div>
          <div class="row settings-row threshold-row" :class="{ 'is-disabled': !settings.batteryGuard }">
            <div class="row-copy"><div id="battery-threshold-label" class="row-title">Stop below</div></div>
            <div class="segmented" role="group" aria-labelledby="battery-threshold-label"><button v-for="threshold in thresholds" :key="threshold" :aria-pressed="settings.batteryThreshold === threshold" :disabled="busy || !settings.batteryGuard" @click="patch({ batteryThreshold: threshold })">{{ threshold }}%</button></div>
          </div>
          <div class="row settings-row">
            <div class="row-copy"><div id="low-power-label" class="row-title">Stop in Low Power Mode</div><p class="row-hint">When it turns on while on battery.</p></div>
            <AppSwitch aria-labelledby="low-power-label" :model-value="settings.stopInLowPowerMode" :disabled="busy" @update:model-value="patch({ stopInLowPowerMode: $event })"/>
          </div>
        </div>
      </section>

      <section class="section" aria-labelledby="notifications-title">
        <div class="section-head"><h2 id="notifications-title" class="section-label">Notifications</h2></div>
        <div class="group">
          <div class="row settings-row">
            <div class="row-copy"><div id="notify-end-label" class="row-title">When a session ends</div><p class="row-hint">Also when the battery stops it.</p></div>
            <AppSwitch aria-labelledby="notify-end-label" :model-value="settings.notifyOnEnd" :disabled="busy" @update:model-value="patch({ notifyOnEnd: $event })"/>
          </div>
          <div class="row settings-row">
            <div class="row-copy"><div id="notify-trigger-label" class="row-title">When a trigger or agent ends</div><p class="row-hint">For example “{{ isMac ? 'Xcode' : 'ffmpeg' }} quit.” or “Claude Code is waiting for you in wick.”</p></div>
            <AppSwitch aria-labelledby="notify-trigger-label" :model-value="settings.notifyOnTrigger" :disabled="busy" @update:model-value="patch({ notifyOnTrigger: $event })"/>
          </div>
        </div>
      </section>

      <section class="section" aria-labelledby="history-title">
        <div class="section-head"><h2 id="history-title" class="section-label">History</h2></div>
        <div class="group">
          <div class="row settings-row">
            <div class="row-copy"><div id="keep-history-label" class="row-title">Keep a history</div><p class="row-hint">Per day, on this device only, for 30 days.</p></div>
            <AppSwitch aria-labelledby="keep-history-label" :model-value="settings.keepHistory" :disabled="busy" @update:model-value="patch({ keepHistory: $event })"/>
          </div>
          <div class="row settings-row">
            <div class="row-copy"><div class="row-title">Last 7 days</div><p class="row-hint">{{ hasHistory(history) ? `${minutesText(totalMinutes(history))} awake` : 'Nothing recorded yet.' }}</p></div>
            <button class="button" :disabled="busy || !hasHistory(history)" @click="clearHistory">Clear history</button>
          </div>
        </div>
      </section>

      <section class="section" aria-labelledby="appearance-title">
        <div class="section-head"><h2 id="appearance-title" class="section-label">Appearance</h2></div>
        <div class="group">
          <div class="row settings-row theme-row">
            <div class="row-copy"><div id="theme-label" class="row-title">Theme</div></div>
            <div class="segmented theme-options" role="group" aria-labelledby="theme-label"><button v-for="theme in themes" :key="theme.id" :aria-pressed="settings.theme === theme.id" :disabled="busy" @click="patch({ theme: theme.id })"><AppIcon :name="theme.icon" :size="13"/>{{ theme.label }}</button></div>
          </div>
        </div>
      </section>

      <UpdateSettings :state="updateState" :busy="updateBusy" :demo="demo" :auto-check="settings.autoCheckUpdates" :settings-busy="busy" @check="$emit('checkUpdate')" @install="$emit('installUpdate')" @auto-check="patch({ autoCheckUpdates: $event })"/>
    </div>
  </div>
</template>
