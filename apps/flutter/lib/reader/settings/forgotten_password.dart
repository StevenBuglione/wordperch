import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../account_enrollment.dart';
import '../i18n/language.dart';
import 'heading.dart';
import 'phone_rows.dart';
import 'route.dart';

Future<EnrollmentKind?> chooseForgottenPassword(
  BuildContext context, {
  required bool admin,
}) => showReaderSheet<EnrollmentKind>(
  context: context,
  constraints: const BoxConstraints(maxWidth: 520),
  backgroundColor: preferenceBackground(context, sheet: true),
  rounded: true,
  timing: SheetMotion.form,
  builder: (context) => _ForgottenPassword(admin: admin),
);

class _ForgottenPassword extends StatelessWidget {
  const _ForgottenPassword({required this.admin});
  final bool admin;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SettingsHeading(
            w.forgottenPassword,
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
                  PhoneRow(
                    w.forgottenRecovery,
                    subtitle: w.forgottenRecoveryNote,
                    leading: const PreferenceIcon(
                      'identity',
                      Icons.lock_reset_rounded,
                    ),
                    onTap: () => Navigator.pop(context, EnrollmentKind.recover),
                  ),
                  if (!admin)
                    PhoneRow(
                      w.forgottenCode,
                      subtitle: w.forgottenCodeNote,
                      leading: const PreferenceIcon('keys', Icons.key_rounded),
                      onTap: () => Navigator.pop(context, EnrollmentKind.code),
                    ),
                ],
                indent: 62,
                elevated: true,
                footer: admin ? w.forgottenAdmin : null,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
