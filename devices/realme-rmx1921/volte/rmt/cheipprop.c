/*
 * realme XT: Android system properties for realme's own rmt_storage, which
 * runs in a small read-only Android environment with no property service.
 * Preloaded into it (LD_PRELOAD): property_get reads /cheip/android.prop
 * (key=value lines, the stock values), property_set keeps values in memory
 * so the program reads back what it set. Built with the Android NDK.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>

#define PROP_VALUE_MAX 92

struct prop { char *k, *v; struct prop *next; };
static struct prop *props;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int loaded;

static void put(const char *k, const char *v)
{
	struct prop *p;

	for (p = props; p; p = p->next)
		if (!strcmp(p->k, k)) {
			free(p->v);
			p->v = strdup(v);
			return;
		}
	p = calloc(1, sizeof(*p));
	if (!p)
		return;
	p->k = strdup(k);
	p->v = strdup(v);
	p->next = props;
	props = p;
}

static void load(void)
{
	char line[512];
	FILE *f;

	loaded = 1;
	f = fopen("/cheip/android.prop", "re");
	if (!f)
		return;
	while (fgets(line, sizeof(line), f)) {
		char *eq = strchr(line, '='), *nl = strchr(line, '\n');

		if (nl)
			*nl = 0;
		if (line[0] == '#' || !eq)
			continue;
		*eq = 0;
		put(line, eq + 1);
	}
	fclose(f);
}

int property_get(const char *key, char *value, const char *default_value)
{
	const char *v = NULL;
	struct prop *p;
	int len;

	pthread_mutex_lock(&lock);
	if (!loaded)
		load();
	for (p = props; p; p = p->next)
		if (!strcmp(p->k, key)) {
			v = p->v;
			break;
		}
	if (!v)
		v = default_value ? default_value : "";
	len = strlen(v);
	if (len >= PROP_VALUE_MAX)
		len = PROP_VALUE_MAX - 1;
	memcpy(value, v, len);
	value[len] = 0;
	pthread_mutex_unlock(&lock);
	return len;
}

int property_set(const char *key, const char *value)
{
	pthread_mutex_lock(&lock);
	if (!loaded)
		load();
	put(key, value ? value : "");
	pthread_mutex_unlock(&lock);
	fprintf(stderr, "cheipprop: set %s=%s\n", key, value ? value : "");
	return 0;
}
