/*
 * realme / Oppo NV backup ("CNV") image for '/oppo/oem_partion'.
 *
 * realme phones (seen on the realme XT, RMX1921, sdm710) keep a backup of
 * the modem's critical NV items, the IMEI among them, in two partitions:
 * oppodycnvbk (dynamic) and oppostanvbk (static). Each holds one entry per
 * board variant:
 *
 *   offset 0x00  super block, 7 x u32: 0, version (1), 0, 0, sector size
 *                (512), sector count, entry count
 *   offset 0x1c  entry count x { u32 start sector, u32 board index,
 *                                u32 data size, u32 0 }
 *
 * The stock rmt_storage does not hand the raw partition to the modem. When
 * the modem reads '/oppo/oem_partion' it picks the entry of this board from
 * both partitions and builds one image at the start of the "oembackup"
 * shared memory (rmtfs client 4), ignoring the iovec addresses:
 *
 *   +0x00  header: u8 0x5a, 3 x u8 0, u32 dynamic size, u32 static size,
 *          u16 info size (0x190), u16 0
 *   +0x10  the board's entry from oppodycnvbk
 *   ...    the board's entry from oppostanvbk
 *   ...    0x190 bytes of info:
 *          +0x000 u32 length of everything before the info block
 *          +0x004 u16 0x100 when 256 bytes of PCB data follow at +0x006
 *          +0x106 u8 0x80 when the two strings below are present
 *          +0x107 build id (sys.build.display.full_id), NUL-terminated
 *          +0x147 network serial (ro.oppo.network.serialno), NUL-terminated
 *          +0x188 u32 storage chip id
 *          +0x18c u8 1 when +0x18d holds the IMEISV software version
 *
 * Only reads are served: the partitions are never written.
 *
 * Optional values come from the environment, so device data never has to
 * be part of the sources:
 *   RMTFS_REALME_FULL_ID  build id, e.g. RMX1921_11_C.14_210724_00000000
 *   RMTFS_REALME_SERIAL   network serial
 *   RMTFS_REALME_SVN      IMEISV software version number (0-98)
 */
#include <sys/types.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "rmtfs.h"

#define CNV_SECTOR_SIZE		512
#define CNV_MAX_ENTRIES		256
#define CNV_INFO_SIZE		0x190
#define CNV_HEADER_SIZE		0x10
#define CNV_MAX_IMAGE		(1024 * 1024)

static int realme_board = -1;
static uint8_t *realme_image;
static size_t realme_image_len;

void realme_nv_init(int board_index)
{
	realme_board = board_index;
}

bool realme_nv_enabled(void)
{
	return realme_board >= 0;
}

static void put_le32(uint8_t *p, uint32_t v)
{
	p[0] = v;
	p[1] = v >> 8;
	p[2] = v >> 16;
	p[3] = v >> 24;
}

static void put_le16(uint8_t *p, uint16_t v)
{
	p[0] = v;
	p[1] = v >> 8;
}

static uint32_t get_le32(const uint8_t *p)
{
	return p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24;
}

/* Read this board's entry of one CNV partition into a new buffer. */
static int cnv_read_entry(const char *dir, const char *label, uint8_t **data, uint32_t *size)
{
	uint8_t sb[0x1c];
	uint8_t *table = NULL;
	uint32_t entries;
	uint32_t sector_size;
	char path[256];
	uint32_t i;
	int ret = -ENOENT;
	int fd;

	snprintf(path, sizeof(path), "%s/%s", dir, label);
	fd = open(path, O_RDONLY);
	if (fd < 0) {
		fprintf(stderr, "[realme-nv] failed to open %s: %s\n", path, strerror(errno));
		return -errno;
	}

	if (pread(fd, sb, sizeof(sb), 0) != sizeof(sb)) {
		fprintf(stderr, "[realme-nv] %s: short read of super block\n", label);
		ret = -EIO;
		goto out;
	}

	sector_size = get_le32(sb + 0x10);
	entries = get_le32(sb + 0x18);
	if (get_le32(sb + 0x04) != 1 || sector_size != CNV_SECTOR_SIZE ||
	    entries == 0 || entries > CNV_MAX_ENTRIES) {
		fprintf(stderr, "[realme-nv] %s: not a CNV partition (version %u, sector size %u, %u entries)\n",
			label, get_le32(sb + 0x04), sector_size, entries);
		ret = -EINVAL;
		goto out;
	}

	table = malloc(entries * 16);
	if (!table) {
		ret = -ENOMEM;
		goto out;
	}

	if (pread(fd, table, entries * 16, sizeof(sb)) != (ssize_t)(entries * 16)) {
		fprintf(stderr, "[realme-nv] %s: short read of entry table\n", label);
		ret = -EIO;
		goto out;
	}

	for (i = 0; i < entries; i++) {
		const uint8_t *e = table + i * 16;
		uint32_t start = get_le32(e);
		uint32_t board = get_le32(e + 4);
		uint32_t len = get_le32(e + 8);

		if (board != (uint32_t)realme_board)
			continue;

		if (len == 0 || len > CNV_MAX_IMAGE) {
			fprintf(stderr, "[realme-nv] %s: entry %u has bad size %u\n", label, i, len);
			ret = -EINVAL;
			goto out;
		}

		*data = malloc(len);
		if (!*data) {
			ret = -ENOMEM;
			goto out;
		}

		if (pread(fd, *data, len, (off_t)start * sector_size) != (ssize_t)len) {
			fprintf(stderr, "[realme-nv] %s: short read of entry %u\n", label, i);
			free(*data);
			*data = NULL;
			ret = -EIO;
			goto out;
		}

		*size = len;
		fprintf(stderr, "[realme-nv] %s: board %d = entry %u, sector %u, %u bytes\n",
			label, realme_board, i, start, len);
		ret = 0;
		goto out;
	}

	fprintf(stderr, "[realme-nv] %s: no entry for board %d\n", label, realme_board);

out:
	free(table);
	close(fd);
	return ret;
}

/*
 * PCB record, as the stock rmt_storage reads it: 0xb7 bytes at 0x428000 in
 * opporeserve1 (UFS phones): u8 length, length + 6 bytes of data, a 128 byte
 * RSA signature at +0x37. It is passed on as 256 bytes: u8 length, the
 * length + 6 data bytes, then bytes 0x27..0xb6 of the record. Stock checks
 * the signature first; here only the shape is checked, the record is this
 * phone's own.
 */
#define PCB_OFFSET_UFS		0x428000
#define PCB_RECORD_SIZE		0xb7

static void realme_read_pcb(const char *dir, uint8_t *out)
{
	uint8_t rec[PCB_RECORD_SIZE];
	char path[256];
	unsigned int n;
	int fd;

	snprintf(path, sizeof(path), "%s/opporeserve1", dir);
	fd = open(path, O_RDONLY);
	if (fd < 0) {
		fprintf(stderr, "[realme-nv] no %s, no PCB data\n", path);
		return;
	}
	if (pread(fd, rec, sizeof(rec), PCB_OFFSET_UFS) != sizeof(rec)) {
		fprintf(stderr, "[realme-nv] cannot read PCB record\n");
		close(fd);
		return;
	}
	close(fd);

	n = rec[0];
	if (n == 0 || 1 + n + 6 + (PCB_RECORD_SIZE - 0x27) > 256 || n + 7 > 0x37) {
		fprintf(stderr, "[realme-nv] PCB record empty or odd (%u), skipped\n", n);
		return;
	}
	out[0] = n;
	memcpy(out + 1, rec + 1, n + 6);
	memcpy(out + n + 7, rec + 0x27, PCB_RECORD_SIZE - 0x27);
}

/* Stock: the first 4 bytes of the SoC serial number text, read as a u32. */
static void realme_read_chip_id(uint8_t *out)
{
	int fd = open("/sys/devices/soc0/serial_number", O_RDONLY);

	if (fd < 0)
		return;
	if (read(fd, out, 4) != 4)
		memset(out, 0, 4);
	close(fd);
}

static int realme_nv_build(const char *dir)
{
	uint8_t *dyn = NULL;
	uint8_t *sta = NULL;
	uint32_t dyn_len = 0;
	uint32_t sta_len = 0;
	const char *full_id;
	const char *serial;
	const char *svn;
	uint8_t *info;
	size_t len;
	int ret;

	ret = cnv_read_entry(dir, "oppodycnvbk", &dyn, &dyn_len);
	if (ret < 0)
		return ret;

	ret = cnv_read_entry(dir, "oppostanvbk", &sta, &sta_len);
	if (ret < 0) {
		free(dyn);
		return ret;
	}

	len = CNV_HEADER_SIZE + dyn_len + sta_len + CNV_INFO_SIZE;
	if (len > CNV_MAX_IMAGE) {
		fprintf(stderr, "[realme-nv] image too large (%zu bytes)\n", len);
		free(dyn);
		free(sta);
		return -E2BIG;
	}

	realme_image = calloc(1, len);
	if (!realme_image) {
		free(dyn);
		free(sta);
		return -ENOMEM;
	}

	realme_image[0] = 0x5a;
	put_le32(realme_image + 4, dyn_len);
	put_le32(realme_image + 8, sta_len);
	put_le16(realme_image + 12, CNV_INFO_SIZE);
	memcpy(realme_image + CNV_HEADER_SIZE, dyn, dyn_len);
	memcpy(realme_image + CNV_HEADER_SIZE + dyn_len, sta, sta_len);
	free(dyn);
	free(sta);

	info = realme_image + CNV_HEADER_SIZE + dyn_len + sta_len;
	put_le32(info, CNV_HEADER_SIZE + dyn_len + sta_len);

	full_id = getenv("RMTFS_REALME_FULL_ID");
	serial = getenv("RMTFS_REALME_SERIAL");
	if (full_id && serial && strlen(full_id) >= 1 && strlen(full_id) <= 0x3f &&
	    strlen(serial) >= 1 && strlen(serial) <= 0x3f) {
		info[0x106] = 0x80;
		memcpy(info + 0x107, full_id, strlen(full_id) + 1);
		memcpy(info + 0x147, serial, strlen(serial) + 1);
	}

	svn = getenv("RMTFS_REALME_SVN");
	if (svn && *svn) {
		long v = strtol(svn, NULL, 10);

		if (v >= 0 && v < 0x63) {
			info[0x18c] = 1;
			info[0x18d] = v;
		}
	}

	realme_read_pcb(dir, info + 6);
	if (info[6])
		put_le16(info + 4, 0x100);

	realme_read_chip_id(info + 0x188);

	realme_image_len = len;
	fprintf(stderr, "[realme-nv] image ready: %zu bytes (dynamic %u, static %u, info %s%s%s%s)\n",
		len, dyn_len, sta_len, info[0x106] ? "ids " : "", info[0x18c] ? "svn " : "",
		info[6] ? "pcb " : "", get_le32(info + 0x188) ? "chip" : "");
	return 0;
}

/*
 * Answer a modem read of '/oppo/oem_partion': copy the image to the start
 * of the oembackup memory. Writes are ignored (the partitions stay as they
 * are). Returns 0 on success.
 */
int realme_nv_iovec(struct rmtfs_mem *oem_mem, bool is_write, const char *storage_dir)
{
	ssize_t n;
	int ret;

	if (is_write) {
		fprintf(stderr, "[realme-nv] modem write to the NV backup ignored (read-only)\n");
		return 0;
	}

	if (!realme_image) {
		ret = realme_nv_build(storage_dir);
		if (ret < 0)
			return ret;
	}

	n = rmtfs_mem_write(oem_mem, rmtfs_mem_base_address(oem_mem), realme_image, realme_image_len);
	if (n != (ssize_t)realme_image_len) {
		fprintf(stderr, "[realme-nv] failed to write the image to the oembackup memory\n");
		return -EIO;
	}

	fprintf(stderr, "[realme-nv] served %zu bytes to the modem\n", realme_image_len);
	return 0;
}
