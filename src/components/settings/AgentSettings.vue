<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import type { AgentConnection } from '../../lib/model'
import { connectionAction, connectionStatus, trustFile } from '../../lib/agents'
import { device } from '../../lib/platform'
import AppIcon from '../AppIcon.vue'
import AppSwitch from '../ui/AppSwitch.vue'

export type AgentBridge = {
  list: () => Promise<AgentConnection[]>
  connect: (agent: AgentConnection['agent']) => Promise<AgentConnection[]>
  disconnect: (agent: AgentConnection['agent']) => Promise<AgentConnection[]>
}

const props = defineProps<{ enabled: boolean; settingsBusy: boolean; bridge: AgentBridge }>()
const emit = defineEmits<{ enabled: [value: boolean] }>()
const connections = ref<AgentConnection[] | null>(null)
const loadError = ref<string | null>(null)
const working = ref<AgentConnection['agent'] | null>(null)
const confirming = ref<AgentConnection['agent'] | null>(null)
const errors = ref<Partial<Record<AgentConnection['agent'], string>>>({})
const labels = { connect: 'Connect', disconnect: 'Disconnect', reconnect: 'Reconnect' } as const
const configVariables = { claude: 'CLAUDE_CONFIG_DIR', codex: 'CODEX_HOME' } as const
const dots = { connected: 'dot-accent', disconnected: 'dot-hollow', stale: 'dot-warning', missing: 'dot-hollow', error: 'dot-danger' } as const

function tone(connection: AgentConnection): 'warning' | 'danger' | null {
  if (connection.status === 'error') return 'danger'
  return connection.status === 'stale' || (connection.status === 'connected' && connection.error) ? 'warning' : null
}

/** Splits a status line so the files it names can be set in monospace. */
function statusParts(connection: AgentConnection): { text: string; path: boolean }[] {
  const paths = [connection.file, trustFile(connection)].filter((path): path is string => Boolean(path))
  let parts = [{ text: connectionStatus(connection), path: false }]
  for (const path of paths) {
    parts = parts.flatMap(part => part.path ? [part] : part.text.split(path).flatMap((text, index) => [...(index ? [{ text: path, path: true }] : []), { text, path: false }]))
  }
  return parts.filter(part => part.text)
}

async function load(): Promise<void> {
  loadError.value = null
  try {
    connections.value = await props.bridge.list()
  } catch (error) {
    loadError.value = (error as Error).message
  }
}

function focusAction(agent: AgentConnection['agent'], selector = '.connection-action'): void {
  void nextTick(() => document.querySelector<HTMLButtonElement>(`[data-agent="${agent}"] ${selector}`)?.focus())
}

async function run(connection: AgentConnection, action: 'connect' | 'disconnect'): Promise<void> {
  if (working.value) return
  working.value = connection.agent
  errors.value = { ...errors.value, [connection.agent]: undefined }
  try {
    connections.value = await (action === 'connect' ? props.bridge.connect : props.bridge.disconnect)(connection.agent)
    confirming.value = null
  } catch (error) {
    errors.value = { ...errors.value, [connection.agent]: (error as Error).message }
    confirming.value = null
  } finally {
    working.value = null
    focusAction(connection.agent)
  }
}

function activate(connection: AgentConnection): void {
  const action = connectionAction(connection)
  if (action === 'connect') {
    confirming.value = connection.agent
    focusAction(connection.agent, '.confirm-connect')
  } else {
    void run(connection, action === 'reconnect' ? 'connect' : 'disconnect')
  }
}

function cancel(agent: AgentConnection['agent']): void {
  confirming.value = null
  focusAction(agent)
}

onMounted(load)
</script>

<template>
  <section class="section agent-settings" aria-labelledby="agents-title">
    <div class="section-head"><h2 id="agents-title" class="section-label">Agents</h2></div>
    <div class="group">
      <div class="row settings-row">
        <div class="row-copy"><div id="agents-enabled-label" class="row-title">Keep awake while agents work</div><p class="row-hint">Lets your {{ device }} sleep when they finish or wait for you.</p></div>
        <AppSwitch aria-labelledby="agents-enabled-label" :model-value="enabled" :disabled="settingsBusy" @update:model-value="emit('enabled', $event)"/>
      </div>
      <div v-if="loadError" class="row settings-row connection-load-error" role="alert"><AppIcon name="alert" :size="14"/><p class="row-copy">{{ loadError }}</p><button class="button" @click="load">Try again</button></div>
      <div v-else-if="!connections" class="connection-loading" role="status"><span class="sr-only">Checking agents…</span><div v-for="index in 2" :key="index" class="row" aria-hidden="true"><span class="skeleton skeleton-icon"/><div class="row-copy"><span class="skeleton skeleton-title"/><span class="skeleton skeleton-hint"/></div><span class="skeleton skeleton-action"/></div></div>
      <ul v-else class="connection-list" aria-label="Agent connections">
        <li v-for="connection in connections" :key="connection.agent" class="connection-row" :data-agent="connection.agent" :class="`is-${connection.status}`">
          <div class="row settings-row">
            <span class="row-icon"><AppIcon :name="connection.agent" :size="14"/></span>
            <div class="row-copy">
              <span :id="`connection-${connection.agent}`" class="row-title">{{ connection.name }}</span>
              <span class="row-hint status settings-status connection-status" :class="tone(connection) ? `is-${tone(connection)}` : null" :role="connection.status === 'error' ? 'alert' : undefined"><span class="dot" :class="dots[connection.status === 'connected' && connection.error ? 'stale' : connection.status]"/><span><template v-for="(part, index) in statusParts(connection)" :key="index"><code v-if="part.path">{{ part.text }}</code><template v-else>{{ part.text }}</template></template></span></span>
            </div>
            <button v-if="confirming !== connection.agent" class="button connection-action" :disabled="connection.status === 'missing' || working !== null" :aria-busy="working === connection.agent" :aria-describedby="`connection-${connection.agent}`" @click="activate(connection)">{{ working === connection.agent ? 'Working…' : labels[connectionAction(connection)] }}</button>
          </div>
          <div v-if="confirming === connection.agent" class="connection-confirm" role="group" :aria-label="`Connect ${connection.name}`" @keydown.esc.stop.prevent="cancel(connection.agent)">
            <p v-if="trustFile(connection) === null">Adds hooks to <code>{{ connection.file }}</code>. The file is backed up first.</p>
            <p v-else-if="trustFile(connection) === connection.file">Adds hooks to <code>{{ connection.file }}</code> and marks them trusted there. The file is backed up first.</p>
            <p v-else>Adds hooks to <code>{{ connection.file }}</code> and marks them trusted in <code>{{ trustFile(connection) }}</code>. Both files are backed up first.</p>
            <p class="row-hint">Wick reads <code>{{ configVariables[connection.agent] }}</code> from its own environment, not from your shell profile.</p>
            <div class="connection-confirm-actions">
              <button class="button" @click="cancel(connection.agent)">Cancel</button>
              <button class="button button-primary confirm-connect" :disabled="working !== null" @click="run(connection, 'connect')">{{ working === connection.agent ? 'Connecting…' : 'Connect' }}</button>
            </div>
          </div>
          <p v-if="errors[connection.agent] && errors[connection.agent] !== connectionStatus(connection)" class="row-error connection-error" role="alert">{{ errors[connection.agent] }}</p>
        </li>
      </ul>
    </div>
    <p class="settings-caption">Other agents and scripts: <code>wick run -- &lt;command&gt;</code></p>
  </section>
</template>
