import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';

const askHistoryKey = 'ask.keepDays';
const askHistoryDays = {
  '7': '7 days',
  '30': '30 days',
  '90': '90 days',
  '365': '1 year',
  '0': 'Forever',
};

Future<bool> confirmAskHistory(
  BuildContext context,
  String? current,
  String next,
) async {
  final shorter =
      next != '0' &&
      (current == '0' ||
          int.parse(next) < (int.tryParse(current ?? '') ?? 365));
  final w = context.words;
  return !shorter ||
      await confirmChange(
        context,
        w.clientShortenAskHistory,
        w.clientOlderEntriesMayBePermanentlyRemovedAcross,
        w.clientChangeRetention,
      );
}

class AskHistoryKept extends StatefulWidget {
  const AskHistoryKept(this.account, {super.key});
  final ReaderAccount account;
  @override
  State<AskHistoryKept> createState() => _AskHistoryKeptState();
}

class _AskHistoryKeptState extends State<AskHistoryKept> {
  late Future<Values> request = widget.account.preferences();

  Future<void> choose(String? current, String next) async {
    if (!await confirmAskHistory(context, current, next) || !mounted) return;
    final saved = widget.account.change(askHistoryKey, next);
    try {
      await saved;
      if (mounted) setState(() => request = saved);
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) => Pending(
    request,
    (values) => PhoneGroup([
      PhoneChoice<String>(
        context.words.settingsKeepAskHistory,
        {
          '7': context.words.settingsKeep_7,
          '30': context.words.settingsKeep_30,
          '90': context.words.settingsKeep_90,
          '365': context.words.settingsKeepYear,
          '0': context.words.settingsKeepForever,
        },
        values[askHistoryKey] ?? '90',
        (next) => choose(values[askHistoryKey], next),
      ),
    ]),
    retry: () => setState(() => request = widget.account.preferences()),
  );
}
