import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/fit_words.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'sign_in.dart';
import 'sign_in_controller.dart';
import 'sign_in_problem.dart';

class AccountTerms extends StatelessWidget {
  const AccountTerms(this.flow, {super.key});
  final SignInController flow;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final shown = flow.account.disclosure;
    if (shown == null) return const SizedBox.shrink();
    final problem = flow.problem;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        gap(12),
        for (final point in shown.points)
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
        if (problem != null)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(4, 0, 4, 16),
              child: text(
                signInProblem(w, problem) ?? w.optionsAiProblemProviderOff,
                15,
                color: tone.notice,
              ),
            ),
          ),
        gap(4),
        FilledButton(
          onPressed: flow.saving ? null : flow.agree,
          child: Text(
            flow.saving
                ? w.optionsChecking
                : shown.adultsOnly
                ? w.connectTermsAgreeAdult
                : w.connectTermsAgree,
            textAlign: TextAlign.center,
          ),
        ),
        if (flow.account.manageAt case final page?)
          TextButton(
            onPressed: () => openProvider(context, page, inside: true),
            child: FitWords(
              w.connectManageAt(page.host),
              const TextStyle(),
              beside: 100,
              align: TextAlign.center,
            ),
          ),
      ],
    );
  }
}
