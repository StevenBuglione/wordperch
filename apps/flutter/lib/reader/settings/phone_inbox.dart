import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../admin/common.dart' show dateAt;
import '../i18n/language.dart';
import 'phone_rows.dart';
import 'route.dart';

class PhoneInbox extends StatelessWidget {
  const PhoneInbox(
    this.entries,
    this.markRead,
    this.refresh,
    this.open,
    this.secure, {
    required this.helper,
    required this.pause,
    super.key,
  });
  final List<News> entries;
  final VoidCallback markRead;
  final RefreshCallback? refresh;
  final ValueChanged<String> open;
  final ValueChanged<News> secure;
  final ValueChanged<String> helper;
  final Future<bool> Function(News item) pause;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    if (entries.isEmpty) {
      return AccountList(
        refresh,
        children: [
          Padding(
            padding: const EdgeInsets.all(32),
            child: Column(
              children: [
                ExcludeSemantics(
                  child: WpGlyph(
                    Icons.notifications_none_rounded,
                    size: 48,
                    color: tones.secondary,
                  ),
                ),
                gap(14),
                text(
                  w.libraryInboxNothingNew,
                  24,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
                gap(8),
                text(
                  w.libraryInboxNothingNewNote,
                  18,
                  color: muted,
                  align: TextAlign.center,
                  phone: PhoneText.body,
                ),
              ],
            ),
          ),
        ],
      );
    }

    final unread = entries.where((item) => item.unread).length;
    return AccountList.builder(
      refresh,
      padding: accountInsets(context),
      itemCount: entries.length + 1,
      itemBuilder: (context, index) {
        if (index == 0) {
          return _InboxSummary(unread, markRead);
        }
        final row = entries[index - 1];
        final id = row.book;
        const edge = Radius.circular(24);
        final curve = BorderRadius.vertical(
          top: index == 1 ? edge : Radius.zero,
          bottom: index == entries.length ? edge : Radius.zero,
        );
        return Material(
          key: ValueKey(row.id),
          color: preferenceSurface(context),
          borderRadius: curve,
          clipBehavior: Clip.antiAlias,
          child: Column(
            children: [
              if (index > 1)
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 64, end: 18),
                  child: Divider(
                    height: 1,
                    thickness: .6,
                    color: tones.ink.withValues(
                      alpha: tones == Tones.contrast ? .55 : .14,
                    ),
                  ),
                ),
              PhoneRow(
                row.title,
                subtitle: row.security
                    ? '${row.body}\n${dateAt(context, row.at)}'
                    : row.body,
                leading: _NewsSymbol(row),
                onTap: row.security
                    ? () => secure(row)
                    : row.helper != null
                    ? () => helper(row.helper!)
                    : id == null
                    ? null
                    : () => open(id),
                below: row.helper == null ? null : _PauseHelper(row, pause),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _PauseHelper extends StatefulWidget {
  const _PauseHelper(this.row, this.pause);
  final News row;
  final Future<bool> Function(News item) pause;

  @override
  State<_PauseHelper> createState() => _PauseHelperState();
}

class _PauseHelperState extends State<_PauseHelper> {
  bool _paused = false;

  Future<void> _pause() async {
    final paused = await widget.pause(widget.row);
    if (mounted) setState(() => _paused = paused);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final helper = widget.row.title;
    final name = _paused
        ? words.helpersPausedOne(helper)
        : words.helpersPauseOne(helper);
    final line = Container(
      constraints: const BoxConstraints(minHeight: 44),
      alignment: AlignmentDirectional.centerStart,
      child: text(
        name,
        PhoneText.body.size,
        tracking: -.3,
        color: _paused ? Tones.of(context).secondary : Tones.of(context).accent,
      ),
    );
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: _paused
          ? Semantics(liveRegion: true, child: line)
          : Press(name, _pause, line, radius: UiCorner.small, grow: false),
    );
  }
}

class _InboxSummary extends StatelessWidget {
  const _InboxSummary(this.unread, this.markRead);
  final int unread;
  final VoidCallback markRead;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Semantics(
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 12, 6),
        child: IndexedStack(
          index: unread > 0 ? 0 : 1,
          alignment: AlignmentDirectional.centerStart,
          children: [
            SizedBox(
              width: double.infinity,
              child: Wrap(
                alignment: WrapAlignment.spaceBetween,
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: 8,
                children: [
                  text(
                    w.settingsInboxNew(unread, unread),
                    18,
                    color: muted,
                    phone: PhoneText.body,
                  ),
                  Press(
                    w.clientMarkAllAsRead,
                    markRead,
                    Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 11,
                      ),
                      child: text(
                        w.clientMarkAllAsRead,
                        18,
                        color: Tones.of(context).accent,
                        tracking: -.2,
                        phone: PhoneText.body,
                      ),
                    ),
                  ),
                ],
              ),
            ),
            text(
              w.clientYouReCaughtUp,
              18,
              color: muted,
              phone: PhoneText.body,
            ),
          ],
        ),
      ),
    );
  }
}

class _NewsSymbol extends StatelessWidget {
  const _NewsSymbol(this.row);
  final News row;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final (name, icon) = switch (row.kind) {
      'book' || 'books' => ('reading', Icons.menu_book_outlined),
      'xray' => ('xray', Icons.center_focus_weak),
      'draft' => ('notes', Icons.edit_note_outlined),
      'loan' => ('connections', Icons.book_outlined),
      'helper' => ('notes', Icons.lightbulb_outline),
      'security' => ('identity', Icons.shield_outlined),
      _ => ('feedback', Icons.mail_outline),
    };
    return Semantics(
      label: row.unread ? context.words.libraryVolumeUnread : null,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          PreferenceIcon(name, icon),
          PositionedDirectional(
            start: -5,
            top: -5,
            child: AnimatedScale(
              scale: row.unread ? 1 : 0,
              duration: motion(context, 190),
              curve: Curves.easeOut,
              child: Container(
                width: 14,
                height: 14,
                decoration: BoxDecoration(
                  color: tone.accent,
                  shape: BoxShape.circle,
                  border: Border.all(
                    color: preferenceSurface(context),
                    width: 2,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
