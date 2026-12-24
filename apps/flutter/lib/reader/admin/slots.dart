import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../session_host.dart';
import '../setup_page.dart';
import 'door.dart';

Widget adminSignInPage(
  Access access, {
  required VoidCallback entered,
  bool byCode = false,
  bool runsServer = false,
}) => AdminEntrance(
  access,
  entered: entered,
  byCode: byCode,
  runsServer: runsServer,
);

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
