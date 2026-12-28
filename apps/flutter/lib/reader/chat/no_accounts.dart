import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

class NoAccounts extends StatelessWidget {
  const NoAccounts({super.key});
  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      padding: const EdgeInsets.all(28),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(
            context.words.composerNeedsAccount,
            PhoneType.row,
            color: muted,
            align: TextAlign.center,
            height: 1.35,
          ),
        ],
      ),
    ),
  );
}
