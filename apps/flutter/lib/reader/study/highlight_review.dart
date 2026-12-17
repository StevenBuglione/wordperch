import '../../approval/provider_mark.dart';
import '../i18n/language.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/computer_links.dart';
import '../../data/highlight_routes.dart';
import '../../data/study.dart';
import '../../domain/highlight_target.dart';
import '../../kit.dart';
import '../intelligence/sign_in.dart';
import 'save.dart';

class HighlightReview extends StatefulWidget {
  const HighlightReview(
    this.study,
    this.note,
    this.source,
    this.kept, {
    required this.choices,
    this.account,
    this.restored,
    required this.read,
    required this.close,
    required this.reset,
    required this.settings,
    super.key,
  });
  final Study study;
  final String note;
  final Json source;
  final KeptParagraphs kept;
  final List<Choice> choices;
  final PersonalModel? account;
  final StudyPlan? restored;
  final ValueChanged<StudyPlan?> read;
  final ValueChanged<bool> close;
  final VoidCallback reset;
  final Future<void> Function() settings;
  @override
  State<HighlightReview> createState() => _HighlightReviewState();
}

class _HighlightReviewState extends State<HighlightReview> {
  late final target = widget.account != null
      ? HighlightTarget.personal
      : HighlightTarget.of(
          widget.restored?.modelId ?? widget.choices.first.id,
        )!;
  late Choice? selected = widget.choices.firstOrNull;
  late bool picking = target.fixed && widget.restored == null;
  late StudyPlan? plan = widget.restored;
  StudyRun? run;
  StudyPage? page;
  bool pending = false, retry = false, failed = false, restoring = false;
  String? outcome;

  @override
  void initState() {
    super.initState();
    if (plan != null || widget.account != null) unawaited(load());
  }

  @override
  void dispose() {
    unawaited(run?.cancel());
    super.dispose();
  }

  Future<void> load() async {
    if (pending || picking || page != null || failed && !retry) return;
    pending = true;
    final prior = plan;
    restoring = prior != null;
    failed = retry = false;
    try {
      if (prior != null) {
        page = await widget.study.restoreHighlight(prior, widget.source);
      } else {
        final active = run = widget.study.start();
        final account = widget.account;
        page = account == null
            ? await active.highlight(widget.note, widget.source, selected!)
            : await explainPersonal(
                widget.study,
                active,
                widget.note,
                widget.source,
                account,
              );
        plan = active.plan;
      }
    } catch (e) {
      failed = true;
      retry = prior != null && e is ApiFailure && e.unavailable;
      if (mounted &&
          prior == null &&
          target != HighlightTarget.practice &&
          run != null) {
        try {
          final devices = await ComputerLinks(
            widget.study.api,
            widget.study.reader,
          ).devices();
          outcome = devices
              .where((d) => d.trial?.operation == run!.id)
              .singleOrNull
              ?.trial
              ?.status;
        } on Object {
          /* Keep the conservative error message. */
        }
      }
    }
    if (mounted) {
      setState(() => pending = false);
      widget.reset();
    }
  }

  void submit() {
    if (pending) return;
    unawaited(load());
    setState(() {});
    widget.reset();
  }

  void close() {
    unawaited(run?.cancel());
    widget.close(run != null || plan != null);
  }

  Future<void> settings() async {
    if (pending) return;
    final prior = plan;
    final restore = page != null && prior != null;
    if (restore) {
      setState(() {
        page = null;
        plan = prior.forReturn();
        pending = restoring = true;
      });
    }
    await widget.settings();
    if (mounted && restore) {
      pending = false;
      submit();
    }
  }

  (String, String) copy(Json? point) {
    if (restoring && failed) {
      return (
        'Explanation unavailable',
        retry
            ? 'Your library is unavailable. Try again when you’re connected.'
            : 'This answer expired or couldn’t be verified. No new request was sent to a model.',
      );
    }
    if (restoring && pending) {
      return ('Checking explanation', 'Checking access to this answer…');
    }
    if (outcome == 'declined') {
      return ('Request declined', 'Nothing was sent to a model.');
    }
    if (outcome == 'limit' && target.live) {
      return ('Plan limit reached', 'Check your usage in ChatGPT.');
    }
    if (outcome == 'changed') {
      return (
        'Connection changed',
        'Check your account and model before trying again.',
      );
    }
    if (failed) {
      return (
        'Request ended',
        target.live
            ? 'No verified explanation came back. A sent request may have used plan allowance. WordPerch won’t retry.'
            : 'The request was declined, expired or couldn’t be verified. No other model was used.',
      );
    }
    if (pending) {
      final a = widget.account;
      return (
        'Waiting for approval',
        a != null
            ? '${a.title} · Account ${a.slot + 1}. Review this passage in WordPerch Personal. Stopping after approval may still use your plan.'
            : target.live
            ? 'Approve once in WordPerch Personal. After dispatch, stopping may still use your ChatGPT plan or credits.'
            : 'Check this passage in WordPerch Personal. Choose Allow once or Cancel.',
      );
    }
    if (page != null) {
      if (point == null) {
        return (
          'Original passage',
          'The passage didn’t support the returned explanation.',
        );
      }
      return (
        point['kind'] == 'Detail' ? 'A detail to notice' : 'Your explanation',
        switch (target) {
          HighlightTarget.personal =>
            'Supporting passage · Chapter ${widget.source['chapter']}',
          HighlightTarget.practice => 'Practice reader · No charge',
          _ =>
            '${plan!.model}  ·  ${target.live ? "Using ChatGPT plan" : "Simulated answer"}',
        },
      );
    }
    return (
      picking ? 'Choose a model' : 'Explain this highlight?',
      switch (target) {
        HighlightTarget.practice =>
          'Only this passage goes to the practice reader on your computer. Your note stays private. No account or credits needed.',
        HighlightTarget.sample =>
          'Try an explanation with a simulated model. Your note stays private. No account or credits needed.',
        _ =>
          'Only this fictional passage goes to OpenAI after approval. This uses your ChatGPT plan or credits. Your note stays private.',
      },
    );
  }

  Widget passage() {
    final quote = widget.source['quote'] as String;
    final detail =
        page?.blocks
                .where((b) => b['ai'] == true && b['kind'] == 'Detail')
                .singleOrNull?['text']
            as String?;
    final at = detail == null
        ? -1
        : quote.toLowerCase().indexOf(detail.toLowerCase());
    if (at < 0 || detail == null || at + detail.length > quote.length) {
      return text(quote, 19, book: true, height: 1.35);
    }
    final end = at + detail.length;
    return Text.rich(
      TextSpan(
        children: [
          TextSpan(text: quote.substring(0, at)),
          TextSpan(
            text: quote.substring(at, end),
            style: const TextStyle(backgroundColor: Color(0x57ffc35c)),
          ),
          TextSpan(text: quote.substring(end)),
        ],
      ),
      style: const TextStyle(
        fontFamily: 'Newsreader',
        fontSize: 17,
        height: 1.35,
      ),
    );
  }

  Widget controls((int, Json)? point) {
    final chapter = widget.source['chapter'];
    return Wrap(
      spacing: 10,
      runSpacing: 10,
      children: [
        if (run == null && plan == null) ...[
          if (picking)
            for (final choice in widget.choices)
              action(choice.label, null, () {
                setState(() {
                  selected = choice;
                  picking = false;
                });
                widget.reset();
              })
          else if (target.fixed)
            action(selected!.label, Icons.chevron_right, () {
              setState(() => picking = true);
              widget.reset();
            }),
          if (!picking)
            action(
              context.words.notesSendForApproval,
              Icons.arrow_forward,
              submit,
              primary: true,
            ),
        ] else ...[
          if (retry)
            action(
              context.words.notesRestoreExplanation,
              Icons.refresh,
              submit,
            ),
          Semantics(
            label: 'Read passage in chapter $chapter',
            child: action(
              'Chapter $chapter',
              Icons.menu_book_outlined,
              () => widget.read(page == null ? null : plan),
            ),
          ),
          if (point != null &&
              point.$2['kind'] == 'Meaning' &&
              plan?.supportsSaving == true)
            ParagraphSave(
              widget.study,
              plan!,
              point.$1,
              'note',
              'Save to Notes',
              widget.kept,
            ),
        ],
        if (target.live)
          action(
            context.words.settingsManageUsage,
            Icons.open_in_new,
            () => openProvider(
              context,
              Uri.parse('https://chatgpt.com/settings/usage'),
            ),
            flat: true,
          ),
        if (target != HighlightTarget.practice)
          action(
            target.live
                ? context.words.notesManageConnection
                : context.words.notesPracticeSettings,
            Icons.settings_outlined,
            settings,
            flat: true,
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final point = page?.blocks.indexed
        .where((e) => e.$2['ai'] == true)
        .firstOrNull;
    final (heading, body) = copy(point?.$2);
    final name = target == HighlightTarget.personal
        ? 'ChatGPT plan · ${plan?.model ?? widget.account?.title ?? ""}'
        : target.live
        ? 'Using ChatGPT plan'
        : 'My computer';
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) close();
      },
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              if (target == HighlightTarget.personal) ...[
                ProviderMark.openai.glyph(20),
                const SizedBox(width: 10),
              ],
              Expanded(child: text(name, 15, color: muted)),
              action(
                pending
                    ? context.words.studyStop
                    : run == null && plan == null
                    ? context.words.commonCancel
                    : context.words.commonDone,
                Icons.close,
                close,
                first: true,
              ),
            ],
          ),
          gap(10),
          Semantics(
            header: true,
            liveRegion: true,
            child: text(heading, 25, book: true, bold: true),
          ),
          if (point != null && point.$2['kind'] != 'Detail') ...[
            gap(14),
            text(point.$2['text'] as String, 20, height: 1.37),
          ],
          gap(12),
          text(body, 15, color: muted, height: 1.35),
          gap(16),
          passage(),
          gap(16),
          if (!pending) controls(point) else const LinearProgressIndicator(),
        ],
      ),
    );
  }
}
