import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../i18n/language.dart';
import '../session_host.dart';
import '../settings/phone_rows.dart';
import '../setup_page.dart';
import 'backups.dart';
import 'common.dart';
import 'owner_sign_in.dart';
import 'place.dart';
import 'plugins.dart';
import 'server_status.dart';
import 'updates.dart';

Widget adminSignInPage(Access access, {required VoidCallback entered}) =>
    OwnerSignIn(access, entered: entered);

Widget setupWizardPage(
  BuildContext context,
  Access access, {
  required bool reading,
}) => SetupPage(
  access,
  reading: reading,
  done: (reader) => SessionHost.finish(context, reader),
  openAdmin: () => Navigator.pop(context),
);

Widget serverAlertsRow(
  Api api,
  Json overview, {
  required ValueChanged<OwnerPlace> open,
  required VoidCallback setUp,
}) => ServerStatus(api, overview, open: open, setUp: setUp);

Widget pluginsPage(Api api) => OwnerPlugins(api, part: PluginPart.installed);

Widget customPluginsPage(Api api) => OwnerPlugins(api, part: PluginPart.custom);

Widget backupsPage(Api api) => OwnerBackups(api);

Widget updatesPage(Api api) => OwnerUpdates(api);

Widget serverUpdateRow(
  BuildContext context,
  Json overview, {
  required VoidCallback open,
}) => PhoneRow(
  OwnerPlace.updates.title(context.words, phone: true),
  leading: PreferenceIcon(OwnerPlace.updates.name, OwnerPlace.updates.icon),
  value: overview['version'] as String?,
  onTap: open,
);
