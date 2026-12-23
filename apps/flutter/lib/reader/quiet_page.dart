import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/ground.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_timeline.dart';
import 'page_underlay.dart';
import 'reading_session.dart';

bool showPageProgress(BuildContext context) =>
    StyleScope.of(
      context,
    )?.settings.chrome.enabled('playerProgress', fallback: false) ??
    false;

double pageBottomInset(BuildContext context) =>
    showPageProgress(context) ? 68 : 45;

double pageTimelineWidth(BuildContext context) {
  final d = displayOf(context);
  return d.narrow
      ? 400.0
      : d.panelLayout
      ? 560.0
      : double.infinity;
}

class QuietPage extends StatelessWidget {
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
  Widget build(BuildContext context) {
    final d = displayOf(context), words = context.words;
    final progress = showPageProgress(context);
    final bottom = pageBottomInset(context);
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
                PageHeading(
                  session,
                  book,
                  r,
                  quiet: true,
                  about: about,
                  centered: anchored,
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
              child: Padding(
                padding: EdgeInsets.only(top: top, bottom: bottom),
                child: child,
              ),
            ),
          ),
          if (!expanded) ...[
            Align(
              alignment: Alignment.topCenter,
              child: SizedBox(height: top, child: quietBar()),
            ),
            if (portrait && !r.look.paged)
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
            Align(
              alignment: Alignment.bottomCenter,
              child: Padding(
                padding: EdgeInsets.symmetric(horizontal: side),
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
