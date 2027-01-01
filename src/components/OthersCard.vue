<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import AppTooltip from './ui/AppTooltip.vue'
import type { Other } from '../lib/model'
import { otherDetail } from '../lib/others'
import { device } from '../lib/platform'

const props = defineProps<{ others: Other[]; also: boolean }>()
const list = ref<HTMLUListElement | null>(null)
const clipped = ref<number[]>([])
let observer: ResizeObserver | undefined
const marked = (other: Other): boolean => other.display && Boolean(other.parent || other.reason)
const reason = (other: Other): string => otherDetail({ ...other, display: other.display && !marked(other) })

// Only a row whose text is cut off needs the tooltip, and the tab stop that opens it.
function measure(): void {
  clipped.value = [...list.value?.querySelectorAll<HTMLElement>('.other-copy') ?? []]
    .filter(copy => [...copy.children].some(line => line.scrollWidth > line.clientWidth))
    .map(copy => Number(copy.dataset.pid))
}

watch(() => props.others, () => { void nextTick(measure) })
onMounted(() => {
  measure()
  if (typeof ResizeObserver !== 'function' || !list.value) return
  observer = new ResizeObserver(measure)
  observer.observe(list.value)
})
onUnmounted(() => observer?.disconnect())
</script>

<template>
  <section class="section others-card" aria-labelledby="others-label">
    <div class="section-head"><h2 id="others-label" class="section-label">{{ also ? `Also keeping your ${device} awake` : `Keeping your ${device} awake` }}</h2></div>
    <ul ref="list" class="group row-list">
      <li v-for="other in others" :key="other.pid" class="row other-row">
        <span class="row-icon"><AppIcon :name="other.parent || other.name === 'caffeinate' ? 'terminal' : 'app'" :size="15"/></span>
        <AppTooltip :text="clipped.includes(other.pid) ? `${other.name}: ${reason(other)}` : ''">
          <div class="row-copy other-copy" :data-pid="other.pid" :tabindex="clipped.includes(other.pid) ? 0 : undefined">
            <div class="row-title">{{ other.name }}</div>
            <div class="row-hint other-reason">{{ reason(other) }}</div>
          </div>
        </AppTooltip>
        <span v-if="marked(other)" class="row-hint status other-display"><AppIcon name="display" :size="13"/>Display on</span>
      </li>
    </ul>
  </section>
</template>
