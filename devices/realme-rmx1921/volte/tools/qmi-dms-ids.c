/*
 * realme XT diagnostic: why does "DMS Get IDs" (IMEI) fail with
 * MissingArgument? The modem is dual-SIM (DSDS); Android binds its DMS
 * client to a subscription first. This asks Get IDs, binds the client to
 * subscription 1 (DMS Bind Subscription, 0x0048, TLV 0x01 u32), and asks
 * again, printing every answer. Read-only: nothing is stored on the modem.
 * IMEI-like values are printed masked (first 6 characters only).
 *
 * Usage: qmi-dms-ids [bind message id, default 0x48]
 */
#include <errno.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <libqrtr.h>

#define DMS_SERVICE	2
#define GET_IDS		0x25

static uint16_t get16(const uint8_t *p) { return p[0] | p[1] << 8; }
static void put16(uint8_t *p, uint16_t v) { p[0] = v; p[1] = v >> 8; }

static int recv_timeout(int sock, uint8_t *buf, size_t len, uint32_t *node, uint32_t *port, int ms)
{
	struct pollfd pfd = { .fd = sock, .events = POLLIN };
	int n;

	for (;;) {
		n = poll(&pfd, 1, ms);
		if (n == 0)
			return -ETIMEDOUT;
		if (n < 0 && errno == EINTR)
			continue;
		n = qrtr_recvfrom(sock, buf, len, node, port);
		if (n < 0 && (errno == EAGAIN || errno == EINTR))
			continue;
		return n;
	}
}

static void print_tlvs(const uint8_t *p, int len)
{
	int off = 0;

	while (off + 3 <= len) {
		uint8_t t = p[off];
		uint16_t l = get16(p + off + 1);
		const uint8_t *v = p + off + 3;
		int i, printable = l > 0;

		if (off + 3 + l > len)
			break;
		if (t == 0x02 && l == 4) {
			printf("    result: %u, error: %u\n", get16(v), get16(v + 2));
		} else {
			for (i = 0; i < l; i++)
				if (v[i] < 0x20 || v[i] > 0x7e)
					printable = 0;
			if (printable && l >= 8)
				printf("    TLV 0x%02x (%u bytes): \"%.6s...\" (masked)\n", t, l, (const char *)v);
			else {
				printf("    TLV 0x%02x (%u bytes):", t, l);
				for (i = 0; i < l && i < 24; i++)
					printf(" %02x", v[i]);
				printf("\n");
			}
		}
		off += 3 + l;
	}
}

static int request(int sock, uint32_t node, uint32_t port, uint16_t txn, uint16_t msg,
		   const uint8_t *tlv, uint16_t tlv_len)
{
	uint8_t out[128], in[1024];
	uint32_t rnode, rport;
	int n;

	out[0] = 0;	/* request */
	put16(out + 1, txn);
	put16(out + 3, msg);
	put16(out + 5, tlv_len);
	memcpy(out + 7, tlv, tlv_len);
	if (qrtr_sendto(sock, node, port, out, 7 + tlv_len) < 0) {
		perror("send");
		return -1;
	}

	for (;;) {
		n = recv_timeout(sock, in, sizeof(in), &rnode, &rport, 5000);
		if (n < 0) {
			printf("  message 0x%04x: no answer\n", msg);
			return -1;
		}
		if (rport == QRTR_PORT_CTRL || n < 7 || get16(in + 1) != txn)
			continue;
		printf("  message 0x%04x answer (type %u):\n", msg, in[0]);
		print_tlvs(in + 7, n - 7 < get16(in + 5) ? n - 7 : get16(in + 5));
		return 0;
	}
}

int main(int argc, char **argv)
{
	uint16_t bind_msg = argc > 1 ? strtoul(argv[1], NULL, 0) : 0x48;
	uint8_t buf[256];
	uint8_t bind_tlv[7] = { 0x01, 4, 0, 1, 0, 0, 0 };	/* subscription 1 */
	uint32_t node, port, srv_node = 0, srv_port = 0;
	int sock = qrtr_open(0);
	int n;

	if (sock < 0) {
		perror("qrtr_open");
		return 1;
	}
	if (qrtr_new_lookup(sock, DMS_SERVICE, 0, 0) < 0) {
		perror("qrtr_new_lookup");
		return 1;
	}

	/* control messages: NEW_SERVER (type 4) for each DMS instance */
	while (!srv_port) {
		n = recv_timeout(sock, buf, sizeof(buf), &node, &port, 5000);
		if (n < 0) {
			fprintf(stderr, "no DMS service found\n");
			return 1;
		}
		if (port == QRTR_PORT_CTRL && n >= 20 && buf[0] == 4) {
			uint32_t service = buf[4] | buf[5] << 8 | buf[6] << 16 | (uint32_t)buf[7] << 24;
			uint32_t snode = buf[12] | buf[13] << 8 | buf[14] << 16 | (uint32_t)buf[15] << 24;
			uint32_t sport = buf[16] | buf[17] << 8 | buf[18] << 16 | (uint32_t)buf[19] << 24;

			if (service == DMS_SERVICE && sport) {
				srv_node = snode;
				srv_port = sport;
			}
		}
	}
	printf("DMS service at %u:%u\n", srv_node, srv_port);

	printf("1) Get IDs, no binding:\n");
	request(sock, srv_node, srv_port, 1, GET_IDS, NULL, 0);
	printf("2) Bind Subscription (0x%04x) to subscription 1:\n", bind_msg);
	request(sock, srv_node, srv_port, 2, bind_msg, bind_tlv, sizeof(bind_tlv));
	printf("3) Get IDs after binding:\n");
	request(sock, srv_node, srv_port, 3, GET_IDS, NULL, 0);
	return 0;
}
