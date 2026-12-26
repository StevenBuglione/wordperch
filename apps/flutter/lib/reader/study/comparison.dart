import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/study.dart';
import '../../domain/ai_problems.dart';
import '../../domain/reading_models.dart';
import '../../domain/spending.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'evidence.dart';
import 'layout.dart';
import 'place.dart';
import 'save.dart';

class Comparison extends StatefulWidget {
  const Comparison(
    this.study,
    this.request,
    this.plan,
    this.first,
    this.selected,
    this.kept,
    this.place,
    this.read,
    this.close, {
    super.key,
  });
  final StudyPlace place;
  final Study study;
  final Json request;
  final StudyPlan plan;
  final StudyPage first;
  final ReadingModel selected;
  final KeptParagraphs kept;
  final ValueChanged<Json> read;
  final VoidCallback close;
  @override
  State<Comparison> createState() => _ComparisonState();
}

class _ComparisonState extends State<Comparison> {
  late final run = widget.study.start();
  StudyPage? other;
  StudyPlan? approval;
  String? problem;
  final response = Completer<bool>();
  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> load() async {
    try {
      final prior = widget.place.compared;
      final result = prior != null
          ? await widget.study.restore(prior.plan, original: widget.first)
          : await run.compare(
              widget.request,
              widget.plan,
              widget.first,
              widget.selected,
              confirm: (p) {
                if (!mounted) return Future.value(false);
                setState(() => approval = p);
                return response.future;
              },
            );
      if (mounted) {
        setState(() {
          widget.place.compared ??= ComparisonPlace(
            widget.selected,
            run.plan!.forReturn(),
          );
          other = result;
        });
      }
    } on StudyFailed catch (e) {
      if (mounted) {
        setState(() => problem = context.words.studyCompareKept(e.message));
      }
    } on Object catch (e) {
      if (mounted) {
        setState(() => problem = _why(e is ApiFailure ? e.code : ''));
      }
    }
  }

  String _why(String code) {
    final words = context.words;
    final known = aiRefusal(code);
    return switch (code) {
      'intelligence_confirmation_required' => words.studyCompareNotCompared,
      'intelligence_comparison_used' => words.studyCompareUsed,
      'intelligence_comparison_limit' => words.studyCompareRequestLimit,
      'intelligence_limit_spend' => words.studyCompareDailyLimit,
      'remote_provider_consent_required' => words.studyCompareConsent,
      _ when known != null => words.studyCompareKept(known),
      _ => words.studyCompareFailed,
    };
  }

  @override
  void dispose() {
    if (!response.isCompleted) response.complete(false);
    unawaited(run.cancel());
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final waiting = other == null && problem == null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: action(
            waiting ? context.words.commonCancel : context.words.commonDone,
            Icons.close,
            widget.close,
            tv: tv,
          ),
        ),
        gap(14),
        StudyColumns(
          _Answer(
            widget.study,
            widget.first,
            widget.plan,
            widget.kept,
            widget.read,
            widget.place,
            false,
          ),
          other != null
              ? _Answer(
                  widget.study,
                  other!,
                  widget.place.compared!.plan,
                  widget.kept,
                  widget.read,
                  widget.place,
                  true,
                )
              : problem != null
              ? Semantics(
                  liveRegion: true,
                  child: text(problem!, tv ? 24 : 16, phone: PhoneText.body),
                )
              : approval != null
              ? _Cost(approval!, (allow) {
                  if (!response.isCompleted) response.complete(allow);
                  setState(() => approval = null);
                })
              : const LinearProgressIndicator(),
        ),
      ],
    );
  }
}

class _Answer extends StatefulWidget {
  const _Answer(
    this.study,
    this.page,
    this.plan,
    this.kept,
    this.read,
    this.place,
    this.second,
  );
  final StudyPlace place;
  final bool second;
  final Study study;
  final StudyPage page;
  final StudyPlan plan;
  final KeptParagraphs kept;
  final ValueChanged<Json> read;
  @override
  State<_Answer> createState() => _AnswerState();
}

class _AnswerState extends State<_Answer> {
  int get at => widget.second ? widget.place.second : widget.place.first;
  set at(int index) {
    if (widget.second) {
      widget.place.second = index;
    } else {
      widget.place.first = index;
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final page = widget.page;
    final lines = page.blocks.indexed
        .where((e) => e.$2['ai'] == true && e.$2['kind'] != 'Question')
        .toList();
    if (lines.isEmpty) return const SizedBox.shrink();
    final (i, b) = lines[at.clamp(0, lines.length - 1)];
    final source = page.sources[(b['sources'] as List).first as int];
    final value = b['text'] as String? ?? '';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          widget.plan.answerLabel ?? widget.plan.recipient,
          tv ? 28 : 19,
          bold: true,
          phone: PhoneText.body,
        ),
        gap(12),
        if (b['kind'] == 'Detail')
          QuotedLine(source['quote'] as String, value, detail: true)
        else
          text(
            value,
            tv ? 31 : 21,
            book: !displayOf(context).mobile,
            height: 1.42,
            phone: PhoneText.lead,
          ),
        gap(16),
        if (lines.length > 1)
          Row(
            children: [
              IconButton(
                tooltip: context.words.studyPreviousMoment,
                onPressed: at == 0 ? null : () => setState(() => at--),
                icon: const WpGlyph(Icons.chevron_left),
              ),
              Expanded(child: StudyMeter(at + 1, lines.length)),
              IconButton(
                tooltip: context.words.studyNextMoment,
                onPressed: at + 1 == lines.length
                    ? null
                    : () => setState(() => at++),
                icon: const WpGlyph(Icons.chevron_right),
              ),
            ],
          ),
        Wrap(
          runSpacing: 10,
          spacing: 10,
          children: [
            action(
              context.words.studyReadPassage,
              Icons.menu_book,
              () => widget.read(source),
              tv: tv,
            ),
            if (widget.plan.supportsSaving && page.canSave(i))
              ParagraphSave(
                widget.study,
                widget.plan,
                i,
                'note',
                context.words.studySaveToNotes,
                widget.kept,
                key: ValueKey(i),
              ),
          ],
        ),
      ],
    );
  }
}

class _Cost extends StatelessWidget {
  const _Cost(this.plan, this.answer);
  final StudyPlan plan;
  final ValueChanged<bool> answer;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final shared = plan.billing == sharedProgram;
    final credit =
        !shared &&
        plan.billing != 'chatgpt-plan' &&
        !programPayers.contains(plan.billing);
    final ceiling = plan.cost?['ceiling'] as int?,
        estimate = plan.cost?['estimate'] as int?,
        currency = plan.cost?['currency'] as String?;
    final service = plan.recipient;
    final words = context.words;
    final sent = plan.preview?.sources.take(plan.excerpts) ?? const <Json>[];
    final button = shared
        ? words.studyCompareService(service)
        : !credit
        ? words.studyCompareUsesPlan(service)
        : currency == null
        ? words.studyCompareOnAccount(service)
        : estimate != null
        ? (estimate > 0 && estimate < 50
              ? words.studyCompareForUnder(spendText(50, currency))
              : words.studyCompareForAbout(spendText(estimate, currency)))
        : ceiling != null
        ? words.studyCompareForUpTo(spendText(ceiling, currency))
        : words.studyCompareOnAccount(service);
    final pays = shared
        ? words.studyComparePaysShared
        : !credit
        ? words.studyComparePaysPlan(service)
        : ceiling != null && currency != null
        ? words.studyComparePaysCredits(service, spendText(ceiling, currency))
        : words.studyComparePaysAccount(service);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          words.studyCompareWith(plan.answerLabel),
          tv ? 29 : 20,
          bold: true,
        ),
        gap(12),
        text(
          shared
              ? words.studyCompareDetailShared(service, pays)
              : words.studyCompareDetail(service, pays),
          tv ? 23 : 16,
          height: 1.4,
          phone: PhoneText.body,
        ),
        gap(16),
        Wrap(
          spacing: 12,
          runSpacing: 8,
          children: [
            action(
              words.studyCompareNotNow,
              null,
              () => answer(false),
              tv: tv,
              first: tv,
            ),
            action(button, null, () => answer(true), tv: tv, primary: true),
          ],
        ),
        if (sent.isNotEmpty) ...[
          gap(22),
          text(words.studyCompareSends, tv ? 23 : 16, bold: true),
          for (final passage in sent) ...[
            gap(10),
            text(
              passage['quote'] as String? ?? '',
              tv ? 23 : 16,
              book: true,
              height: 1.45,
              phone: PhoneText.body,
            ),
          ],
        ],
      ],
    );
  }
}
