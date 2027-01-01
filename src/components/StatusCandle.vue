<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ fraction: number; on: boolean; held?: boolean; paused?: boolean; size?: number }>()
const bottom = 38
const top = 18.5
const level = computed(() => props.held || !props.on ? 1 : Math.max(0.12, Math.min(1, props.fraction)))
const surface = computed(() => bottom - (bottom - top) * level.value)
const lit = computed(() => (props.on || props.held) && !props.paused)
const lift = computed(() => ({ transform: `translateY(${surface.value - top}px)` }))
</script>

<template>
  <svg class="status-candle" :class="{ on, held, paused }" :width="size ?? 36" :height="size ?? 36" viewBox="0 0 40 40" aria-hidden="true">
    <rect v-if="!on" class="candle-outline" x="12.75" y="19.25" width="14.5" height="18" rx="2.6"/>
    <rect v-if="on" class="candle-body" x="12" :y="surface" width="16" :height="bottom - surface" rx="2.8"/>
    <path v-if="lit" class="candle-flame" :style="lift" d="M20 2.2c2.6 3.9 4.6 6.4 4.6 9.9a4.6 4.6 0 0 1-9.2 0c0-3.5 2-6 4.6-9.9z"/>
    <path v-else class="candle-wick" :style="lift" d="M20 15.5v3"/>
  </svg>
</template>
