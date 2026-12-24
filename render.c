/* Pixel work for animate.py: characters over coloured cells, soft light, vignette.
   animate.py compiles this by itself when it is missing or out of date. */
#include <stdint.h>
#include <stdlib.h>

/* fg, light: rows*cols*3 floats, 0..255. bg: rows*cols*2*3, upper and lower half of each cell. atlas: one cw*ch byte mask per glyph. */
void render(int rows, int cols, int cw, int ch, const uint8_t *restrict atlas, const uint16_t *restrict glyph,
            const float *restrict fg, const float *restrict bg, const float *restrict light,
            int skip, int height, uint8_t *restrict out)
{
    const int width = cols * cw;
#pragma omp parallel num_threads(4)
    {
        float *lit = malloc(sizeof(float) * 3 * (cols + 2));
#pragma omp for schedule(static)
        for (int y = 0; y < height; y++) {
            const int py = y + skip, r = py / ch, gy = py % ch;
            float fy = (py + 0.5f) / ch - 0.5f;
            if (fy < 0) fy = 0;
            int r0 = (int)fy, r1 = r0 + 1 < rows ? r0 + 1 : r0;
            const float wy = fy - r0, *la = light + r0 * cols * 3, *lb = light + r1 * cols * 3;
            for (int i = 0; i < cols * 3; i++) lit[i + 3] = la[i] + (lb[i] - la[i]) * wy;
            for (int k = 0; k < 3; k++) { lit[k] = lit[k + 3]; lit[(cols + 1) * 3 + k] = lit[cols * 3 + k]; }
            const float dy = 2.0f * y / height - 1;
            uint8_t *p = out + (size_t)y * width * 4;
            const int half = gy * 2 >= ch ? 3 : 0;
            for (int c = 0; c < cols; c++) {
                const int i = (r * cols + c) * 3;
                const float *back = bg + 2 * i + half;
                const uint8_t *mask = atlas + ((size_t)glyph[r * cols + c] * ch + gy) * cw;
                const float dx = 2.0f * c / cols - 1, e = dx * dx * 0.55f + dy * dy * 0.45f, shade = 1 - 0.34f * e * e;
                for (int x = 0; x < cw; x++, p += 4) {
                    const float a = mask[x] * (1 / 255.0f), fx = (x + 0.5f) / cw - 0.5f;
                    const float *l0 = lit + 3 * (c + (fx < 0 ? 0 : 1)), wx = fx < 0 ? fx + 1 : fx;
                    for (int k = 0; k < 3; k++) {
                        float v = back[k] + (fg[i + k] - back[k]) * a;
                        const float l = l0[k] + (l0[k + 3] - l0[k]) * wx;
                        v = (v + l * (1 - v * (1 / 255.0f))) * shade;
                        p[2 - k] = v > 255 ? 255 : v < 0 ? 0 : (uint8_t)v;
                    }
                    p[3] = 255;
                }
            }
        }
        free(lit);
    }
}

/* Lay a premultiplied BGRA picture of the same size over `out`, inside one rectangle. */
void blend(uint8_t *restrict out, const uint8_t *restrict over, int width, int x0, int y0, int w, int h)
{
    for (int y = y0; y < y0 + h; y++) {
        uint8_t *p = out + ((size_t)y * width + x0) * 4;
        const uint8_t *q = over + ((size_t)y * width + x0) * 4;
        for (int x = 0; x < w; x++, p += 4, q += 4) {
            const int rest = 255 - q[3];
            for (int k = 0; k < 3; k++) {
                const int v = q[k] + ((p[k] * rest + 128) * 257 >> 16);
                p[k] = v > 255 ? 255 : v;
            }
        }
    }
}
