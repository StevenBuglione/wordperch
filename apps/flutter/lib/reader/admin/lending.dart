import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class LendingSwitch extends StatelessWidget {
  const LendingSwitch(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminSettings,
    (context, value, page) => Padding(
      padding: const EdgeInsets.only(top: 18),
      child: PhoneGroup([
        PhoneToggle(
          context.words.adminLendingToggle,
          value['lending'] != false,
          (on) =>
              page.send(Operation.updateAdminSettings, body: {'lending': on}),
        ),
      ], footer: context.words.clientLoansLast21DaysAndCanBe),
    ),
  );
}
