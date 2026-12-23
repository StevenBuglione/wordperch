import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/ground.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_room.dart';
import 'page_timeline.dart';
import 'page_tone.dart';
import 'reading_session.dart';

double pageTimelineWidth(BuildContext context) {
  final d = displayOf(context);
  return d.narrow
      ? 400.0
      : d.panelLayout
      ? 560.0
      : double.infinity;
}

class QuietPage extends StatefulWidget {
  const QuietPage(
    this.session,
    this.book,
    this.r, {
    required this.back,
    required this.display,
    required this.switchModes,
    required this.child,
    this.about,
    this.expanded = false,
    this.extra = const [],
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final VoidCallback back, display, switchModes;
  final VoidCallback? about;
  final Widget child;
  final bool expanded;
  final List<Widget> extra;

  @override
  State<QuietPage> createState() => _QuietPageState();
}

class _QuietPageState extends State<QuietPage> {
  late final scrolled = ValueNotifier<double>(
    widget.r.offset == 0 ? 0 : double.infinity,
  );

  @override
  void dispose() {
    scrolled.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final QuietPage(
      :session,
      :book,
      :r,
      :back,
      :display,
      :switchModes,
      :about,
      :child,
      :expanded,
      :extra,
    ) = widget;
    final edges = pageMeetsEdges(context), flowing = edges && !r.look.paged;
    final safe = edges ? MediaQuery.paddingOf(context) : EdgeInsets.zero;
    final d = displayOf(context), words = context.words;
    final progress = showPageProgress(context);
    final bottom = pageBottomInset(
      context,
      paged: r.look.paged,
      safeBottom: safe.bottom,
    );
    final top = pageHeadingHeight(context);
    final side = d.mobile ? 24.0 : 32.0;
    final ink = pageInk(r);
    final portrait = d.readerChrome && !d.short;
    final paper = PageTone.of(r).palette(context).background;
    final timelineWidth = pageTimelineWidth(context);
    final question = PhoneQuestionSlot.of(context);
    final anchored = centerPageHeading(context);
    final titleGap = anchored && !d.short && question == null ? 62.0 : 10.0;
    Widget quietButton(Widget child) => d.mobile && !d.short
        ? ToneScope(
            pageControlsTone(context, paper),
            child: GlassSurface(child: child),
          )
        : child;
    Widget quietBar() => Padding(
      padding: EdgeInsets.symmetric(
        horizontal: anchored
            ? 12
            : d.mobile
            ? 10
            : 32,
      ),
      child: Row(
        children: [
          quietButton(
            pageButton(
              words.clientCloseBook,
              PageIcon.chevronLeft,
              back,
              tint: ink,
            ),
          ),
          SizedBox(width: titleGap),
          Expanded(
            child:
                question ??
                _RisingTitle(
                  flowing ? scrolled : null,
                  PageHeading(
                    session,
                    book,
                    r,
                    quiet: true,
                    about: about,
                    centered: anchored,
                  ),
                ),
          ),
          ...extra,
          if (anchored || question != null) SizedBox(width: titleGap),
          quietButton(
            pageButton(
              words.settingsDisplay,
              PageIcon.type,
              display,
              tint: ink,
            ),
          ),
        ],
      ),
    );
    return Grounded(
      PlainGround.of(paper),
      child: Stack(
        fit: StackFit.expand,
        children: [
          ExcludeFocus(
            excluding: expanded,
            child: ExcludeSemantics(
              excluding: expanded,
              child: flowing
                  ? PageRoom.behindBars(
                      context,
                      scrolled: scrolled,
                      child: child,
                    )
                  : Padding(
                      padding: EdgeInsets.only(
                        top: safe.top + top,
                        bottom: safe.bottom + bottom,
                      ),
                      child: child,
                    ),
            ),
          ),
          if (!expanded) ...[
            Align(
              alignment: Alignment.topCenter,
              child: Padding(
                padding: EdgeInsets.only(top: safe.top),
                child: SizedBox(height: top, child: quietBar()),
              ),
            ),
            if (flowing)
              _FloatingProgress(
                r,
                shown: progress,
                bottom: safe.bottom + dockMargin(safe.bottom),
                open: switchModes,
              )
            else if (portrait && !edges && !r.look.paged)
              Positioned(
                bottom: bottom - 1,
                left: 0,
                right: 0,
                height: 30,
                child: IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [paper.withValues(alpha: 0), paper],
                      ),
                    ),
                  ),
                ),
              ),
            if (!flowing)
              Align(
                alignment: Alignment.bottomCenter,
                child: Padding(
                  padding: EdgeInsets.fromLTRB(side, 0, side, safe.bottom),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: timelineWidth),
                    child: PageTimeline(
                      r,
                      showLabel: progress,
                      open: switchModes,
                    ),
                  ),
                ),
              ),
          ],
        ],
      ),
    );
  }
}

class _RisingTitle extends StatelessWidget {
  const _RisingTitle(this.scrolled, this.child);
  final ValueNotifier<double>? scrolled;
  final Widget child;

  static const _gone = 96.0;

  @override
  Widget build(BuildContext context) {
    final offset = scrolled;
    if (offset == null) return child;
    return ValueListenableBuilder(
      valueListenable: offset,
      child: child,
      builder: (context, value, child) => value >= _gone
          ? const SizedBox.shrink()
          : Transform.translate(offset: Offset(0, -value), child: child),
    );
  }
}

class _FloatingProgress extends StatelessWidget {
  const _FloatingProgress(
    this.r, {
    required this.shown,
    required this.bottom,
    required this.open,
  });
  final ReadingSession r;
  final bool shown;
  final double bottom;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final label = context.words.clientReadingMode;
    if (!shown) {
      return Align(
        alignment: Alignment.bottomCenter,
        child: Semantics(
          container: true,
          button: true,
          label: label,
          onTap: open,
          child: const SizedBox(height: 44, width: double.infinity),
        ),
      );
    }
    final paper = PageTone.of(r).palette(context).background;
    return Positioned(
      left: 24,
      right: 24,
      bottom: bottom,
      child: Center(
        child: ToneScope(
          pageControlsTone(context, paper),
          child: Press(
            label,
            open,
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Center(
                widthFactor: 1,
                heightFactor: 1,
                child: GlassSurface(
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 13,
                      vertical: 6,
                    ),
                    child: text(
                      pageProgressLabel(context, r),
                      13,
                      weight: FontWeight.w500,
                      lines: 1,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
