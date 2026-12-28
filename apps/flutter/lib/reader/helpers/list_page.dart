import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/helpers.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'page.dart';
import 'parts.dart';
import 'pictures.dart';
import 'preview_page.dart';
import 'sent_elsewhere.dart';

Future<void> openHelpers(
  BuildContext context,
  LibrarySession session, {
  WidgetBuilder? bar,
}) => pushHelper<void>(
  context,
  HelpersPage(session, (book) => session.showBook?.call(book)),
  bar: bar,
);

class HelpersPage extends StatefulWidget {
  const HelpersPage(this.session, this.open, {super.key});
  final LibrarySession session;
  final ValueChanged<CatalogBook> open;

  @override
  State<HelpersPage> createState() => _HelpersPageState();
}

class _HelpersPageState extends State<HelpersPage> {
  Helpers? _found;
  Object? _problem;

  HelperDesk get _desk => widget.session.helpers;

  @override
  void initState() {
    super.initState();
    _desk.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    _desk.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final found = await _desk.all();
      if (!mounted) return;
      setState(() {
        _found = found;
        _problem = null;
      });
    } on Object catch (error) {
      if (mounted) setState(() => _problem = error);
    }
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    most: helperColumn,
    ReachTop(
      heading: HelperTop(
        GroupTop(context.words.helpersTitle, edge: HelperTop.edge(context)),
      ),
      (context, status) => RefreshIndicator(
        edgeOffset: status,
        onRefresh: _load,
        child: HelperRoom(
          (context, side) => ListView(
            clipBehavior: Clip.none,
            physics: const AlwaysScrollableScrollPhysics(),
            padding: EdgeInsets.fromLTRB(
              side,
              status + 6,
              side,
              PhoneChrome.clearanceOf(context) + 24,
            ),
            children: [
              ListTitle(context.words.helpersTitle, null),
              ...switch (_found) {
                final found? => _shown(context, found),
                null => [
                  switch (_problem) {
                    final error? => Notice(
                      helperProblem(context, error),
                      retry: _load,
                    ),
                    null => const FrontWaiting([148, 148]),
                  },
                ],
              },
            ],
          ),
        ),
      ),
    ),
  );

  List<Widget> _shown(BuildContext context, Helpers found) {
    final mine = found.helpers;
    final kept = {for (final helper in mine) helper.example};
    final more = [
      for (final example in found.examples)
        if (!kept.contains(example.id)) example,
    ];
    return [
      for (final helper in mine)
        HelperLine(
          widget.session,
          helper,
          () => unawaited(
            pushHelper<void>(
              context,
              HelperPage(widget.session, helper.id, widget.open),
            ),
          ),
        ),
      SentElsewhere(widget.session),
      if (more.isNotEmpty) ...[
        if (mine.isNotEmpty) ...[
          gap(22),
          FrontHeading(context.words.helpersMore),
        ],
        _Examples(
          widget.session,
          more,
          (example) => unawaited(
            pushHelper<void>(
              context,
              HelperPreviewPage(widget.session, example.id, widget.open),
            ),
          ),
        ),
      ],
    ];
  }
}

class HelperLine extends StatelessWidget {
  const HelperLine(this.session, this.helper, this.open, {super.key});
  final LibrarySession session;
  final HelperRow helper;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final waits = helper.state == HelperRowState.waiting;
    final paused = helper.state == HelperRowState.paused;
    final line = paused ? context.words.helpersPaused : helper.line;
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 18),
      child: Press(
        [helper.name_, ?line].join(', '),
        open,
        Row(
          spacing: 16,
          children: [
            HelperTile(
              HelperPicture(
                session,
                example: helper.example,
                books: helper.books,
                quote: helper.quote,
              ),
              82,
              radius: UiCorner.card,
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  text(
                    helper.name_,
                    PhoneText.body.size,
                    weight: FontWeight.w600,
                    tracking: -.4,
                  ),
                  if (line != null)
                    text(
                      line,
                      PhoneText.second.size,
                      tracking: -.2,
                      height: 1.25,
                      weight: waits ? FontWeight.w600 : FontWeight.w400,
                      color: waits ? tone.accent : tone.secondary,
                      lines: 3,
                    ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 20, color: tone.secondary),
          ],
        ),
        radius: UiCorner.small,
        grow: false,
      ),
    );
  }
}

class _Examples extends StatelessWidget {
  const _Examples(this.session, this.examples, this.open);
  final LibrarySession session;
  final List<HelperExample> examples;
  final ValueChanged<HelperExample> open;

  static const _between = 14.0;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: LayoutBuilder(
      builder: (context, box) {
        final across = giantText(context)
            ? 1
            : math.max(2, (box.maxWidth / 230).floor());
        final free = box.maxWidth - _between * (across - 1);
        final width = math.max(0.0, free / across);
        return Wrap(
          spacing: _between,
          runSpacing: 22,
          children: [
            for (final example in examples)
              SizedBox(
                width: width,
                child: Press(
                  example.name_,
                  () => open(example),
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      HelperTile(
                        HelperPicture(
                          session,
                          example: example.id,
                          books: example.books,
                          quote: example.quote,
                        ),
                        width,
                      ),
                      gap(9),
                      text(
                        example.name_,
                        PhoneText.second.size,
                        weight: FontWeight.w600,
                        tracking: -.3,
                      ),
                    ],
                  ),
                  radius: UiCorner.group,
                  grow: false,
                ),
              ),
          ],
        );
      },
    ),
  );
}
