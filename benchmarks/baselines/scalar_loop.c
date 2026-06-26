#include <stdint.h>

int main(void) {
    int32_t i = 0;
    int32_t acc = 0;
    while (i < 20000000) {
        acc = acc + (i % 97);
        i = i + 1;
    }
    return acc % 251;
}
