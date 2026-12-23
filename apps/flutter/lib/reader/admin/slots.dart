import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../session_host.dart';
import '../setup_page.dart';
import 'owner_sign_in.dart';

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
