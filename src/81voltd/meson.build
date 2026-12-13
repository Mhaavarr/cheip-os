project('81voltd', 'c', version : '1.2.0')

libmm = dependency('mm-glib')
libqmi = dependency('qmi-glib')
libqrtr = dependency('qrtr')

qmic = find_program('qmic', required : false)
wrapper = files('qmic_wrapper.sh')

if qmic.found()
  qmi = custom_target('qmi_imsd',
    command : [wrapper, qmic, '@INPUT@', '@OUTDIR@'],
    input : 'imsd.qmi',
    output : ['qmi_imsd.c', 'qmi_imsd.h'])
else
  qmi = custom_target('qmi_imsd',
    command : ['cp', '@INPUT@', '@OUTDIR@'],
    input : ['qmi_imsd.c', 'qmi_imsd.h'],
    output : ['qmi_imsd.c', 'qmi_imsd.h'])
endif

executable('81voltd',
  'main.c',
  'qvd-connection.c',
  'qvd-message.c',
  'qvd-modem.c',
  'qvd-server.c',
  qmi,
  dependencies : [libmm, libqmi, libqrtr],
  install : true)

install_man('81voltd.1')

configure_file(
  input: '81voltd.service.in',
  output: '81voltd.service',
  configuration: { 'bindir': get_option('prefix') / get_option('bindir') },
  install: true,
  install_dir: get_option('prefix') / 'lib' / 'systemd' / 'system'
)

openrcinit = configure_file(
  input: '81voltd.initd.in',
  output: '81voltd.initd',
  configuration: { 'bindir': get_option('prefix') / get_option('bindir') },
)
install_data(openrcinit,
  install_dir: get_option('sysconfdir') / 'init.d',
  install_mode : 'rwxr-xr-x',
  rename: '81voltd'
)
