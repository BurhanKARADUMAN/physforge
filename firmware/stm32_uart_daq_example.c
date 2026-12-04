/*
 * PhysForge — Reference STM32 HAL Dual-Channel ADC -> UART DAQ Firmware
 * Copyright 2026 Burhan Karaduman (Apache-2.0)
 *
 * Protocol: ASCII CSV lines terminated by '\n' at 115200 or 921600 baud:
 *   <ch1_volts>,<ch2_volts>\n
 *
 * IMPORTANT: Hardware sampling rate f_s MUST be driven by a hardware timer
 * (e.g., TIM2 TRGO -> ADC DMA) and configured identically in PhysForge Module 3.
 * Never confuse browser requestAnimationFrame() refresh rate (~60 Hz) with the
 * actual hardware ADC sampling clock.
 */

#include <stdio.h>
#include <stdint.h>

/* Replace with your MCU family HAL header, e.g. #include "stm32f4xx_hal.h" */
#define ADC_FULL_SCALE_COUNTS 4095.0f
#define ADC_VREF_VOLTS        3.3f
#define DMA_HALF_BUFFER_PAIRS 64

typedef struct {
    uint16_t ch1_raw;
    uint16_t ch2_raw;
} adc_pair_t;

static volatile adc_pair_t g_adc_dma_buf[DMA_HALF_BUFFER_PAIRS * 2];

/* User-provided UART transmit wrapper (e.g. HAL_UART_Transmit_DMA) */
extern void physforge_uart_write(const uint8_t *data, uint16_t len);

static void emit_pairs_csv(const volatile adc_pair_t *pairs, uint16_t count) {
    char line[48];
    for (uint16_t i = 0; i < count; ++i) {
        float v1 = ((float)pairs[i].ch1_raw / ADC_FULL_SCALE_COUNTS) * ADC_VREF_VOLTS;
        float v2 = ((float)pairs[i].ch2_raw / ADC_FULL_SCALE_COUNTS) * ADC_VREF_VOLTS;
        int n = snprintf(line, sizeof(line), "%.5f,%.5f\n", v1, v2);
        if (n > 0 && n < (int)sizeof(line)) {
            physforge_uart_write((const uint8_t *)line, (uint16_t)n);
        }
    }
}

/* Call from HAL_ADC_ConvHalfCpltCallback() */
void physforge_on_dma_half_complete(void) {
    emit_pairs_csv(&g_adc_dma_buf[0], DMA_HALF_BUFFER_PAIRS);
}

/* Call from HAL_ADC_ConvCpltCallback() */
void physforge_on_dma_full_complete(void) {
    emit_pairs_csv(&g_adc_dma_buf[DMA_HALF_BUFFER_PAIRS], DMA_HALF_BUFFER_PAIRS);
}
