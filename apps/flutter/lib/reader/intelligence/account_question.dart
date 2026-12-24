import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/api.dart';
import '../../data/api/models.g.dart' show AiQuestion, AiQuestionState;
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../market/sign_in_after.dart';
import '../settings/phone_rows.dart';
import 'sign_in.dart';
import 'sign_in_problem.dart';

Future<void> askQuestion(
  BuildContext context,
  AiAccounts accounts,
  AiAccount account,
) => showPanel<void>(context, _QuestionSheet(accounts, account));

Future<void> finishVoiceAccount(
  BuildContext context,
  Api api,
  String provider,
) async {
  AiSignIn? found;
  try {
    found = await AiSignIn.find(api, provider);
  } on Object catch (_) {}
  if (found == null || !context.mounted) return;
  if (found.account.canStart) {
    await found.start(context);
  } else if (found.account.asks) {
    await askQuestion(context, found.accounts, found.account);
  }
}

class _QuestionSheet extends StatelessWidget {
  const _QuestionSheet(this.accounts, this.account);
  final AiAccounts accounts;
  final AiAccount account;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        header: true,
        child: text(
          context.words.connectQuestionTitle(
            account.question?.vendor ?? account.label,
          ),
          24,
          weight: FontWeight.w700,
          align: TextAlign.center,
          phone: PhoneText.heading,
        ),
      ),
      gap(8),
      AccountQuestion(accounts, account, () => Navigator.pop(context)),
    ],
  );
}

class AccountQuestion extends StatefulWidget {
  const AccountQuestion(this.accounts, this.account, this.done, {super.key});
  final AiAccounts accounts;
  final AiAccount account;
  final VoidCallback done;
  @override
  State<AccountQuestion> createState() => _AccountQuestionState();
}

class _AccountQuestionState extends State<AccountQuestion> {
  late AiQuestion? shown = widget.account.question;
  late bool choice = shown?.choice ?? false;
  bool saving = false;
  String? problem;

  Future<void> agree(AiQuestion question) async {
    setState(() {
      saving = true;
      problem = null;
    });
    try {
      await widget.accounts.answer(widget.account, question, choice: choice);
      if (mounted) widget.done();
    } on Object catch (error) {
      final code = error is ApiFailure && error.status != 0
          ? error.code
          : 'unreachable';
      AiAccount? now;
      try {
        now = await widget.accounts.read(widget.account.id);
      } on Object catch (_) {}
      if (!mounted) return;
      setState(() {
        problem = code;
        if (now?.question case final latest?) {
          if (latest.version != question.version) choice = false;
          shown = latest;
        }
      });
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final question = shown;
    if (question == null) return const SizedBox.shrink();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        gap(12),
        for (final point in question.points)
          Padding(
            padding: const EdgeInsets.fromLTRB(4, 0, 4, 16),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WpGlyph(Icons.info_outline, size: 22, color: tone.accent),
                const SizedBox(width: 14),
                Expanded(
                  child: text(point, 16, height: 1.35, phone: PhoneText.body),
                ),
              ],
            ),
          ),
        PhoneGroup([
          for (final link in question.links)
            if (Uri.tryParse(link.address) case final page?)
              PhoneRow(
                link.label,
                value: page.host,
                onTap: () => openProvider(context, page, inside: true),
              ),
        ]),
        PhoneGroup([
          PhoneToggle(
            question.label,
            choice,
            saving ? null : (value) => setState(() => choice = value),
            subtitle: question.about,
          ),
        ], footer: question.reach),
        if (problem case final code?)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(4, 0, 4, 16),
              child: text(
                signInProblem(w, code) ?? w.optionsAiProblemProviderOff,
                15,
                color: tone.notice,
              ),
            ),
          ),
        FilledButton(
          onPressed: saving ? null : () => agree(question),
          child: Text(
            saving
                ? w.optionsChecking
                : w.connectQuestionAgree(question.vendor),
          ),
        ),
      ],
    );
  }
}

class QuestionRow extends StatelessWidget {
  const QuestionRow(this.account, this.answer, {super.key});
  final AiAccount account;
  final VoidCallback? answer;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final question = account.question;
    if (question == null) return const SizedBox.shrink();
    final vendor = question.vendor;
    final program = '$vendor ${account.label}';
    final chosen = question.choice == true ? w.lockOn : w.lockOff;
    return switch (question.state) {
      AiQuestionState.waiting => PhoneGroup([
        PhoneRow(
          w.connectQuestionTitle(vendor),
          subtitle: w.connectQuestionWaiting,
          onTap: answer,
        ),
      ]),
      AiQuestionState.given => PhoneGroup([
        PhoneRow(question.label, value: chosen, onTap: answer),
      ], footer: w.connectQuestionSent(vendor)),
      AiQuestionState.passed => PhoneGroup([
        PhoneRow(question.label, value: chosen),
      ], footer: w.connectQuestionPassed(program)),
      AiQuestionState.elsewhere => PhoneGroup([
        PhoneRow(question.label),
      ], footer: w.connectQuestionElsewhere(program)),
    };
  }
}
