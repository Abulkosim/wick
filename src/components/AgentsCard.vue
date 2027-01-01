<script setup lang="ts">
import { computed, ref } from 'vue'
import AppIcon from './AppIcon.vue'
import type { Agent } from '../lib/model'
import { agentPlace, agentStatus } from '../lib/agents'
import { device } from '../lib/platform'

const props = defineProps<{ agents: Agent[]; now: number; enabled: boolean; busy: boolean }>()
defineEmits<{ enable: [] }>()
const limit = 4
const expanded = ref(false)
const shown = computed(() => expanded.value || props.agents.length <= limit ? props.agents : props.agents.slice(0, limit - 1))
const hidden = computed(() => props.agents.length - shown.value.length)
const folds = computed(() => props.agents.length > limit)
const glyphs = { claude: 'claude', codex: 'codex', other: 'spark' } as const
const holds = (agent: Agent): boolean => props.enabled && agent.state === 'working' && !agent.paused
</script>

<template>
  <section class="section agents-card" :class="{ 'is-off': !enabled }" aria-labelledby="agents-label">
    <div class="section-head"><h2 id="agents-label" class="section-label">Agents</h2></div>
    <div class="group">
      <ul id="agents-list" class="row-list">
        <li v-for="agent in shown" :key="agent.id" class="row agent-row" :class="{ running: holds(agent) }">
          <span class="row-icon"><AppIcon :name="glyphs[agent.agent]" :size="15"/></span>
          <div class="row-copy agent-copy">
            <div class="row-title">{{ agent.name }}<span v-if="agentPlace(agent)" class="agent-place"> · {{ agentPlace(agent) }}</span></div>
            <div class="row-hint status agent-status"><span class="dot" :class="holds(agent) ? 'dot-accent dot-pulse' : 'dot-hollow'"/>{{ agentStatus(agent, now) }}</div>
          </div>
        </li>
      </ul>
      <button v-if="folds" class="agents-more" aria-controls="agents-list" :aria-expanded="expanded" @click="expanded = !expanded">{{ expanded ? 'Show fewer' : `${hidden} more` }}<AppIcon name="chevron" :size="14"/></button>
      <p v-if="!enabled" class="row agents-off"><span class="row-copy row-hint">Agents don’t keep your {{ device }} awake.</span><button class="button button-small" :disabled="busy" @click="$emit('enable')">Turn on</button></p>
    </div>
  </section>
</template>
