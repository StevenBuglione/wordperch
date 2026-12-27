import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/chat_memory.dart';
import '../../domain/chat_projects.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart' show confirmChange;
import '../chat/phone_sheet.dart';
import '../components.dart' show humanError, toast;
import '../composer/sources.dart';
import '../i18n/language.dart';
import 'ask_words.dart';
import 'heading.dart';
import 'memory.dart';

class KnownPassage extends StatelessWidget {
  const KnownPassage(
    this.known,
    this.open, {
    required this.later,
    this.shared = false,
    super.key,
  });
  final bool shared;
  final List<KnownLine> known;
  final bool later;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    if (known.isEmpty && !later) return const SizedBox(width: double.infinity);
    final w = context.words;
    final passage = known.isEmpty
        ? (shared ? w.aiProjectWaits : w.aiBookKnownOnlyLater)
        : known.take(3).map((line) => line.words).join(' ');
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 26, 20, 0),
      child: Press(
        '${w.aiBookKnown}. $passage',
        open,
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            IgnorePointer(child: ChatHeading(w.aiBookKnown, open: () {})),
            if (known.isEmpty)
              text(
                passage,
                16,
                height: 1.36,
                color: muted,
                phone: PhoneText.second,
              )
            else
              text(passage, 20, book: !displayOf(context).mobile, height: 1.42),
          ],
        ),
        grow: false,
        radius: 12,
      ),
    );
  }
}

Future<void> showKnown(
  BuildContext context,
  BookMemory memory, {
  required String? place,
  required List<KnownLine> fixed,
  required String Function(BuildContext context, KnownSource source) name,
  required ValueChanged<KnownSource> open,
}) => showChatSheet<void>(
  context,
  (w) => w.aiBookKnown,
  (scroll) => ListenableBuilder(
    listenable: memory,
    builder: (_, _) => _Known(memory, scroll, place, fixed, name, open),
  ),
);

Future<void> forgetBook(
  BuildContext context,
  BookMemory memory,
  String place,
) async {
  final sure = await confirmChange(
    context,
    (w) => projectOf(place) == null
        ? w.aiBookForgetAllTitle
        : w.aiProjectForgetAllTitle,
    (w) => w.aiBookForgetAllBody,
    (w) => w.aiBookForgetAllAction,
  );
  if (!sure || !context.mounted) return;
  await _try(context, () => memory.forgetAll(place));
}

Future<bool> _try(BuildContext context, Future<void> Function() change) async {
  try {
    await change();
    return true;
  } on Object catch (error) {
    if (context.mounted) {
      final refused = error is ApiFailure && error.code == 'invalid_ai_known';
      toast(
        context,
        refused ? context.words.aiBookCorrectRefused : humanError(error),
      );
    }
    return false;
  }
}

class _Known extends StatefulWidget {
  const _Known(
    this.memory,
    this.scroll,
    this.place,
    this.fixed,
    this.name,
    this.open,
  );
  final BookMemory memory;
  final ScrollController scroll;
  final String? place;
  final List<KnownLine> fixed;
  final String Function(BuildContext context, KnownSource source) name;
  final ValueChanged<KnownSource> open;

  @override
  State<_Known> createState() => _KnownState();
}

class _KnownState extends State<_Known> {
  final unsaved = <String, String>{};
  String? _chosen;

  BookSpace? get space => widget.memory.of(widget.place ?? '');
  List<KnownLine> get known => space?.known ?? widget.fixed;
  String? get chosen =>
      known.any((line) => line.id == _chosen) ? _chosen : null;

  Future<void> correct(KnownLine line) async {
    final place = widget.place;
    final words = await askForWords(
      context,
      title: context.words.aiBookCorrectTitle,
      words: unsaved[line.id] ?? line.words,
      limit: KnownLine.longest,
      replaces: false,
    );
    if (place == null || words == null || words == line.words || !mounted) {
      return;
    }
    unsaved[line.id] = words;
    if (words.length < KnownLine.shortest) {
      return toast(context, context.words.aiBookCorrectRefused);
    }
    final saved = await _try(
      context,
      () => widget.memory.correct(place, line.id, words),
    );
    if (saved) unsaved.remove(line.id);
  }

  Future<void> forget(KnownLine line) async {
    final place = widget.place;
    final sure = await confirmChange(
      context,
      (w) => w.aiBookForgetTitle,
      (w) => w.aiBookForgetBody,
      (w) => w.aiBookForget,
    );
    if (place == null || !sure || !mounted) return;
    await _try(context, () => widget.memory.forget(place, line.id));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final later = space?.knownLater ?? false;
    final shared = projectOf(widget.place ?? '') != null;
    final forgetAll = shared ? w.aiProjectForgetAll : w.aiBookForgetAll;
    return ListView(
      controller: widget.scroll,
      padding: EdgeInsets.fromLTRB(
        8,
        6,
        8,
        28 + MediaQuery.viewPaddingOf(context).bottom,
      ),
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: text(
            later
                ? (shared ? w.aiProjectWaits : w.aiBookKnownOnlyLater)
                : known.isEmpty
                ? (shared ? w.aiProjectKnownNone : w.aiBookKnownNone)
                : (shared ? w.aiProjectKnownNote : w.aiBookKnownNote),
            16,
            height: 1.36,
            color: muted,
            phone: PhoneText.second,
          ),
        ),
        gap(12),
        for (final line in known)
          AnimatedSize(
            key: ValueKey(line.id),
            duration: motion(context, 260),
            curve: curve,
            alignment: Alignment.topCenter,
            child: _line(context, line),
          ),
        if (!later && (space?.laterKnown ?? 0) > 0)
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 12, 14, 0),
            child: text(
              w.aiBookKnownLater,
              16,
              color: muted,
              phone: PhoneText.second,
            ),
          ),
        if (widget.place case final place? when known.isNotEmpty || later)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Press(
              forgetAll,
              () => unawaited(forgetBook(context, widget.memory, place)),
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 14,
                  vertical: 20,
                ),
                child: text(
                  forgetAll,
                  17,
                  tracking: -.2,
                  color: Theme.of(context).colorScheme.error,
                ),
              ),
              grow: false,
              radius: UiCorner.cell,
            ),
          ),
      ],
    );
  }

  Widget _line(BuildContext context, KnownLine line) {
    final open = chosen == line.id;
    final passed = chosen != null && !open;
    final tone = Tones.of(context);
    final time = motion(context, 260);
    return AnimatedOpacity(
      opacity: passed ? .42 : 1,
      duration: time,
      child: AnimatedContainer(
        duration: time,
        curve: curve,
        margin: EdgeInsets.symmetric(vertical: open ? 8 : 0),
        padding: EdgeInsets.fromLTRB(12, open ? 14 : 10, 12, open ? 0 : 10),
        decoration: BoxDecoration(
          color: open ? tone.control : tone.control.withValues(alpha: 0),
          borderRadius: BorderRadius.circular(UiCorner.card),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              expanded: open,
              selected: open,
              child: Press(
                line.words,
                () => setState(() => _chosen = open ? null : line.id),
                SizedBox(
                  width: double.infinity,
                  child: text(
                    line.words,
                    20,
                    book: !displayOf(context).mobile,
                    height: 1.36,
                  ),
                ),
                grow: false,
                radius: UiCorner.cell,
              ),
            ),
            if (line.byReader)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: text(
                  context.words.aiBookByYou,
                  14,
                  color: muted,
                  phone: PhoneText.second,
                ),
              )
            else
              for (final source in line.sources.take(2))
                _source(context, source),
            if (open) _choices(context, line),
          ],
        ),
      ),
    );
  }

  Widget _choices(BuildContext context, KnownLine line) {
    final w = context.words;
    final tone = Tones.of(context);
    Widget act(String label, IconData icon, VoidCallback run, Color color) =>
        Expanded(
          child: Press(
            label,
            run,
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 50),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: 8,
                children: [
                  WpGlyph(icon, size: 19, color: color),
                  Flexible(
                    child: text(
                      label,
                      17,
                      tracking: -.2,
                      weight: FontWeight.w500,
                      color: color,
                    ),
                  ),
                ],
              ),
            ),
            grow: false,
            radius: UiCorner.cell,
          ),
        );
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Column(
        children: [
          Divider(height: 1, color: tone.ink.withValues(alpha: .12)),
          Row(
            children: [
              act(
                w.aiBookCorrect,
                Icons.edit_outlined,
                () => unawaited(correct(line)),
                tone.ink,
              ),
              act(
                w.aiBookForget,
                Icons.delete_outline,
                () => unawaited(forget(line)),
                Theme.of(context).colorScheme.error,
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _source(BuildContext context, KnownSource source) {
    final name = widget.name(context, source);
    return Semantics(
      label: context.words.aiBookFromChat(name),
      button: true,
      excludeSemantics: true,
      child: ChatSource(name, () {
        Navigator.pop(context);
        widget.open(source);
      }),
    );
  }
}
