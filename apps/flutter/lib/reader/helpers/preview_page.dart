import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/helpers.dart';
import '../../domain/helper_words.dart';
import '../../kit.dart';
import '../../ui/button_width.dart';
import '../../ui/haptics.dart';
import '../components.dart';
import '../front/group_light.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/route.dart';
import '../wide/column.dart';
import 'choose.dart';
import 'diary.dart';
import 'page.dart';
import 'parts.dart';
import 'told.dart';

class HelperPreviewPage extends StatefulWidget {
  const HelperPreviewPage(this.session, this.example, this.open, {super.key});
  final LibrarySession session;
  final String example;
  final ValueChanged<CatalogBook> open;

  @override
  State<HelperPreviewPage> createState() => _HelperPreviewPageState();
}

class _HelperPreviewPageState extends State<HelperPreviewPage> {
  final _operation = HelperDesk.newOperation();
  List<HelperChange> _changes = const [];
  HelperPreview? _preview;
  Object? _problem;
  bool _keeping = false;
  int _asked = 0;

  HelperDesk get _desk => widget.session.helpers;

  @override
  void initState() {
    super.initState();
    unawaited(_look(_changes));
  }

  Future<void> _look(List<HelperChange> changes) async {
    final asked = ++_asked;
    try {
      final found = await _desk.preview(widget.example, changes);
      if (!mounted || asked != _asked) return;
      setState(() {
        _preview = found;
        _changes = changes;
        _problem = null;
      });
    } on Object catch (error) {
      if (!mounted || asked != _asked) return;
      if (_preview == null) return setState(() => _problem = error);
      toast(context, helperProblem(context, error));
    }
  }

  Future<void> _turn(BuildContext word, HelperTurn turn) async {
    await _turned(turn, await chooseWord(word, widget.session, turn));
  }

  Future<void> _turned(HelperTurn turn, String? value) async {
    if (value == null || value == turn.now || !mounted) return;
    await _look(changedTo(_changes, turn.place, value));
  }

  Future<void> _keep(HelperPreview preview) async {
    setState(() => _keeping = true);
    try {
      final helper = await _desk.keep(preview, _changes, _operation);
      if (!mounted) return;
      Haptics.set();
      unawaited(
        pushHelper<void>(
          context,
          HelperPage(widget.session, helper.id, widget.open, ready: helper),
          instead: true,
        ),
      );
    } on Object catch (error) {
      if (!mounted) return;
      final moved = error is ApiFailure && error.code == 'helper_changed';
      toast(
        context,
        moved
            ? context.words.helpersPreviewChanged
            : helperProblem(context, error),
      );
      setState(() => _keeping = false);
      if (moved) await _look(_changes);
    }
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    most: helperColumn,
    ReachTop(
      heading: HelperTop(
        Padding(
          padding: switch (HelperTop.edge(context)) {
            final edge? => EdgeInsets.fromLTRB(edge, 6, edge, 3),
            null => WideColumn.bar(context),
          },
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            heightFactor: 1,
            child: GlassSurface(
              child: circle(
                context.words.commonClose,
                Icons.close_rounded,
                () => Navigator.maybePop(context),
                flat: true,
              ),
            ),
          ),
        ),
      ),
      (context, status) => switch (_preview) {
        final preview? => _shown(context, preview, status),
        null => Padding(
          padding: EdgeInsets.only(top: status + 12),
          child: switch (_problem) {
            final error? => Notice(
              helperProblem(context, error),
              retry: () => unawaited(_look(_changes)),
            ),
            null => const SingleChildScrollView(
              physics: NeverScrollableScrollPhysics(),
              child: FrontWaiting([220, 60, 180]),
            ),
          },
        ),
      },
    ),
  );

  Widget _shown(BuildContext context, HelperPreview preview, double status) {
    final first =
        preview.card.books.firstOrNull ??
        preview.card.quote?.book ??
        preview.card.diary?.entries.firstOrNull?.book;
    final asks = lostWord(preview.sentences.followedBy(preview.also));
    return GroupLight(
      widget.session,
      first == null ? null : coverOf(first),
      child: HelperRoom(
        (context, side) => LayoutBuilder(
          builder: (context, box) => SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              UiEdge.page + side,
              status + 8,
              UiEdge.page + side,
              PhoneChrome.clearanceOf(context) + 20,
            ),
            child: ConstrainedBox(
              constraints: BoxConstraints(
                minHeight:
                    box.maxHeight -
                    status -
                    28 -
                    PhoneChrome.clearanceOf(context),
              ),
              child: Column(
                mainAxisAlignment: asks == null
                    ? MainAxisAlignment.spaceBetween
                    : MainAxisAlignment.start,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _Promise(widget.session, preview),
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 28),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 16,
                      children: [
                        ...allTold(preview.sentences, preview.also, 24, _turn),
                      ],
                    ),
                  ),
                  if (asks != null)
                    CollectionRows(
                      widget.session,
                      asks,
                      (value) => unawaited(_turned(asks, value)),
                    )
                  else
                    _foot(context, preview),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _foot(BuildContext context, HelperPreview preview) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      text(
        preview.may,
        PhoneText.second.size,
        align: TextAlign.center,
        height: 1.35,
        color: quietOnTint(context),
      ),
      gap(18),
      ButtonWidth(
        HelperButton(
          context.words.helpersKeep,
          () => unawaited(_keep(preview)),
          busy: _keeping,
        ),
      ),
      gap(12),
      text(
        context.words.helpersKeepNote,
        PhoneText.note.size,
        align: TextAlign.center,
        color: quietOnTint(context),
      ),
    ],
  );
}

class _Promise extends StatelessWidget {
  const _Promise(this.session, this.preview);
  final LibrarySession session;
  final HelperPreview preview;

  @override
  Widget build(BuildContext context) {
    final card = preview.card;
    final title = text(
      preview.title,
      PhoneText.second.size,
      weight: FontWeight.w600,
      align: TextAlign.center,
      color: quietOnTint(context),
    );
    if (card.diary case final diary?) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(18),
          text(
            diary.title,
            PhoneText.page.size,
            heading: true,
            weight: FontWeight.w700,
            tracking: -.9,
            height: 1.12,
          ),
          gap(6),
          if (diary.entries.isEmpty)
            const DiaryEmpty()
          else ...[
            Align(alignment: AlignmentDirectional.centerStart, child: title),
            gap(16),
            DiaryPaper(session, diary.entries),
          ],
        ],
      );
    }
    if (card.quote case final quote?) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(18),
          Align(alignment: AlignmentDirectional.centerStart, child: title),
          gap(12),
          HelperQuoteFace(quote.text, quote.book),
        ],
      );
    }
    if (card.books.firstOrNull case final book?) {
      final about = [
        ?helperBookTime(context, book),
        ?preview.fitsWords,
      ].join(' · ');
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _Three(session, card.books),
          gap(20),
          title,
          gap(3),
          text(
            book.title,
            PhoneText.title.size,
            heading: true,
            weight: FontWeight.w700,
            tracking: -.6,
            height: 1.2,
            align: TextAlign.center,
          ),
          if (about.isNotEmpty) ...[
            gap(3),
            text(
              about,
              PhoneText.second.size,
              align: TextAlign.center,
              tracking: -.2,
              color: quietOnTint(context),
            ),
          ],
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        gap(18),
        text(
          preview.name_,
          PhoneText.page.size,
          heading: true,
          weight: FontWeight.w700,
          tracking: -.9,
          height: 1.12,
        ),
        if (card.empty case final words?) ...[
          gap(12),
          text(
            words,
            PhoneText.lead.size,
            height: 1.35,
            color: quietOnTint(context),
          ),
        ],
      ],
    );
  }
}

class _Three extends StatelessWidget {
  const _Three(this.session, this.books);
  final LibrarySession session;
  final List<HelperBook> books;

  Widget _side(BuildContext context, int at) => Expanded(
    child: books.length > at
        ? Align(
            alignment: at == 1 ? Alignment.centerRight : Alignment.centerLeft,
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                color: Tones.of(context).canvas.withValues(alpha: .5),
              ),
              child: SeatedCover(session, coverOf(books[at]), 120, widest: 84),
            ),
          )
        : const SizedBox.shrink(),
  );

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Row(
      mainAxisAlignment: MainAxisAlignment.center,
      spacing: 22,
      children: [
        _side(context, 1),
        SeatedCover(
          session,
          coverOf(books.first),
          inSettingsSheet(context) ? 194 : 226,
          widest: 170,
        ),
        _side(context, 2),
      ],
    ),
  );
}
