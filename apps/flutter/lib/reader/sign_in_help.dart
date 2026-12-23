import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/reader_sheet.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

enum SignInHelp { reset, code, server }

Future<SignInHelp?> chooseSignInHelp(
  BuildContext context, {
  required bool server,
}) => showReaderSheet<SignInHelp>(
  context: context,
  constraints: const BoxConstraints(maxWidth: 520),
  backgroundColor: preferenceBackground(context, sheet: true),
  rounded: true,
  timing: SheetMotion.form,
  builder: (context) => _Help(server: server),
);

class _Help extends StatelessWidget {
  const _Help({required this.server});
  final bool server;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    PhoneRow row(
      SignInHelp way,
      String title,
      String note,
      String tint,
      IconData icon,
    ) => PhoneRow(
      title,
      subtitle: note,
      leading: PreferenceIcon(tint, icon),
      onTap: () => Navigator.pop(context, way),
    );
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SettingsHeading(
            w.signInHelp,
            leading: circle(
              w.commonClose,
              Icons.close_rounded,
              () => Navigator.maybePop(context),
            ),
          ),
          Flexible(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
              child: PhoneGroup(
                [
                  row(
                    SignInHelp.reset,
                    w.signInHelpReset,
                    w.signInHelpResetNote,
                    'identity',
                    Icons.lock_reset_rounded,
                  ),
                  row(
                    SignInHelp.code,
                    w.signInHelpCode,
                    w.signInHelpCodeNote,
                    'keys',
                    Icons.key_rounded,
                  ),
                  if (server)
                    row(
                      SignInHelp.server,
                      w.signInHelpServer,
                      w.signInHelpServerNote,
                      'server',
                      Icons.dns_outlined,
                    ),
                ],
                indent: 62,
                elevated: true,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
