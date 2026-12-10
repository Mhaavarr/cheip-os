/*
 * realme XT: the "remote filesystem access" QMI service (RFSA, service 0x1c,
 * version 1, instance 1) that the stock kernel's msm_sharedmem driver
 * offered. The modem asks it where its shared buffers are, by client id:
 * 1 is the rmtfs buffer, 4 realme's NV backup buffer ("oembackup"). Mainline
 * has the buffers (qcom_rmtfs_mem, /sys/class/rmtfs/qcom_rmtfs_memN) but not
 * this service, so the modem never found its NV backup buffer.
 *
 * Request 0x23: TLV 0x01 client id (u32), TLV 0x02 size (u32).
 * Response 0x23: TLV 0x02 result (u16 result, u16 error), TLV 0x10 address
 * (u64) when the client is known.
 */
#include <errno.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <libqrtr.h>

#define RFSA_SERVICE	0x1c
#define RFSA_VERSION	1
#define RFSA_INSTANCE	1
#define GET_BUFF_ADDR	0x23

static int read_hex(const char *path, uint64_t *v)
{
	char buf[64];
	FILE *f = fopen(path, "r");

	if (!f)
		return -1;
	if (!fgets(buf, sizeof(buf), f)) {
		fclose(f);
		return -1;
	}
	fclose(f);
	*v = strtoull(buf, NULL, 0);
	return 0;
}

static int buffer_of(uint32_t client, uint32_t want, uint64_t *addr)
{
	char path[128];
	uint64_t size = 0;

	snprintf(path, sizeof(path), "/sys/class/rmtfs/qcom_rmtfs_mem%u/phys_addr", client);
	if (read_hex(path, addr))
		return -1;
	snprintf(path, sizeof(path), "/sys/class/rmtfs/qcom_rmtfs_mem%u/size", client);
	if (!read_hex(path, &size) && want > size) {
		fprintf(stderr, "rfsa: client %u wants %u bytes, buffer has %llu\n",
			client, want, (unsigned long long)size);
		return -1;
	}
	return 0;
}

static void put16(uint8_t *p, uint16_t v) { p[0] = v; p[1] = v >> 8; }
static void put32(uint8_t *p, uint32_t v) { put16(p, v); put16(p + 2, v >> 16); }
static void put64(uint8_t *p, uint64_t v) { put32(p, v); put32(p + 4, v >> 32); }
static uint16_t get16(const uint8_t *p) { return p[0] | p[1] << 8; }
static uint32_t get32(const uint8_t *p) { return get16(p) | (uint32_t)get16(p + 2) << 16; }

int main(void)
{
	uint8_t buf[256], out[64];
	int sock = qrtr_open(0);

	if (sock < 0) {
		perror("rfsa: qrtr_open");
		return 1;
	}
	if (qrtr_new_server(sock, RFSA_SERVICE, RFSA_VERSION, RFSA_INSTANCE) < 0) {
		perror("rfsa: qrtr_new_server");
		return 1;
	}
	fprintf(stderr, "rfsa: serving buffer addresses (service 0x1c)\n");

	for (;;) {
		uint32_t node, port, client = 0, size = 0;
		uint16_t txn, msg, len, off;
		uint64_t addr = 0;
		int n, found, o;

		/* libqrtr opens the socket non-blocking: wait for a packet. */
		struct pollfd pfd = { .fd = sock, .events = POLLIN };
		if (poll(&pfd, 1, -1) < 0 && errno != EINTR) {
			perror("rfsa: poll");
			return 1;
		}
		n = qrtr_recvfrom(sock, buf, sizeof(buf), &node, &port);
		if (n < 0) {
			if (errno == EINTR || errno == EAGAIN)
				continue;
			perror("rfsa: recv");
			return 1;
		}
		if (port == QRTR_PORT_CTRL || n < 7)
			continue;
		txn = get16(buf + 1);
		msg = get16(buf + 3);
		len = get16(buf + 5);
		if (buf[0] != 0 || msg != GET_BUFF_ADDR || 7 + len > n) {
			fprintf(stderr, "rfsa: ignoring message 0x%x from %u:%u\n", msg, node, port);
			continue;
		}
		for (off = 7; off + 3 <= 7 + len;) {
			uint8_t t = buf[off];
			uint16_t l = get16(buf + off + 1);

			if (t == 0x01 && l == 4)
				client = get32(buf + off + 3);
			else if (t == 0x02 && l == 4)
				size = get32(buf + off + 3);
			off += 3 + l;
		}
		found = buffer_of(client, size, &addr) == 0;
		fprintf(stderr, "rfsa: client %u asks %u bytes: %s 0x%llx\n", client, size,
			found ? "at" : "unknown,", (unsigned long long)addr);

		out[0] = 2;		/* response */
		put16(out + 1, txn);
		put16(out + 3, GET_BUFF_ADDR);
		o = 7;
		out[o] = 0x02; put16(out + o + 1, 4);
		put16(out + o + 3, found ? 0 : 1);	/* result */
		put16(out + o + 5, found ? 0 : 0x10);	/* error: not found */
		o += 7;
		if (found) {
			out[o] = 0x10; put16(out + o + 1, 8);
			put64(out + o + 3, addr);
			o += 11;
		}
		put16(out + 5, o - 7);
		if (qrtr_sendto(sock, node, port, out, o) < 0)
			perror("rfsa: send");
	}
}
