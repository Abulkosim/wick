<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import AppIcon from './AppIcon.vue'
import AppTooltip from './ui/AppTooltip.vue'
import { isMac } from '../lib/platform'
import { formatShortcut, recordShortcut } from '../lib/shortcut'

const props = defineProps<{ modelValue: string | null; disabled: boolean; rejected?: string | null }>()
const emit = defineEmits<{ 'update:modelValue': [value: string | null] }>()
const recording = ref(false)
const error = ref<string | null>(null)
const button = ref<HTMLButtonElement | null>(null)
const modifierSymbols = '⌃⌥⇧⌘'

const keys = computed(() => {
  if (!props.modelValue) return []
  const text = formatShortcut(props.modelValue)
  if (!isMac) return text.split('+')
  const symbols = [...text]
  const held = symbols.findIndex(symbol => !modifierSymbols.includes(symbol))
  return held < 0 ? symbols : [...symbols.slice(0, held), symbols.slice(held).join('')]
})
const problem = computed(() => error.value ?? (props.rejected && !recording.value ? `Couldn’t set ${formatShortcut(props.rejected)}. Try another.` : null))

async function start(): Promise<void> {
  recording.value = true
  error.value = null
  await nextTick()
  button.value?.focus()
}

function stop(): void {
  recording.value = false
  error.value = null
}

function onKeydown(event: KeyboardEvent): void {
  if (!recording.value) return
  if (event.key === 'Tab') return stop()
  event.preventDefault()
  event.stopPropagation()
  if (event.code === 'Escape' && !event.metaKey && !event.ctrlKey && !event.altKey) return stop()
  if ((event.code === 'Backspace' || event.code === 'Delete') && !event.metaKey && !event.ctrlKey && !event.altKey) {
    stop()
    emit('update:modelValue', null)
    return
  }
  const result = recordShortcut(event)
  if (result.kind === 'pending') return
  if (result.kind === 'error') { error.value = result.message; return }
  stop()
  if (result.value !== props.modelValue) emit('update:modelValue', result.value)
}
</script>

<template>
  <div class="row settings-row shortcut-row">
    <div class="row-copy">
      <div id="shortcut-label" class="row-title">Shortcut</div>
      <p id="shortcut-hint" class="row-hint">{{ recording ? `Esc cancels, ${isMac ? '⌫' : 'Backspace'} removes.` : 'Starts or stops anywhere.' }}</p>
    </div>
    <div class="shortcut-field" :class="{ 'is-recording': recording, 'is-invalid': problem, 'has-clear': modelValue && !recording }">
      <button ref="button" class="button shortcut-button" type="button" aria-labelledby="shortcut-label" :aria-describedby="problem ? 'shortcut-error shortcut-hint' : 'shortcut-hint'" :aria-invalid="problem ? true : undefined" :disabled="disabled" @click="recording ? stop() : start()" @keydown="onKeydown" @blur="stop">
        <template v-if="recording"><span class="dot dot-accent dot-pulse"/><span>Type shortcut…</span></template>
        <span v-else-if="modelValue" class="shortcut-keys"><template v-for="(key, index) in keys" :key="index"><span v-if="index && !isMac" class="shortcut-plus">+</span><kbd class="kbd">{{ key }}</kbd></template></span>
        <template v-else><span>Record shortcut</span><AppIcon class="shortcut-glyph" name="keyboard" :size="14"/></template>
      </button>
      <AppTooltip v-if="modelValue && !recording" text="Remove shortcut"><button class="icon-button icon-button-small shortcut-clear" type="button" aria-label="Remove shortcut" :disabled="disabled" @click="emit('update:modelValue', null)"><AppIcon name="close" :size="12"/></button></AppTooltip>
    </div>
    <p v-if="problem" id="shortcut-error" class="row-error" :role="error ? 'alert' : undefined">{{ problem }}</p>
  </div>
</template>
