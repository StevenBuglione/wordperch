import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/editor/manuscript.dart';
import '../../ui/glass_menu.dart';
import '../../ui/riding_title.dart';
import '../../ui/small_title.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/top_row.dart';
import '../i18n/language.dart';

enum NoteOption { history, delete }

class WritingBar extends StatelessWidget implements PreferredSizeWidget {
  const WritingBar({
    required this.title,
    required this.saving,
    required this.close,
    required this.save,
    required this.history,
    required this.changes,
    required this.promptFocus,
    required this.promptHistory,
    required this.manuscript,
    required this.option,
    this.sidebar,
    super.key,
  });

  final Widget? sidebar;
  final String title;
  final bool saving;
  final VoidCallback close, save;
  final UndoHistoryController history, promptHistory;
  final Listenable changes;
  final FocusNode promptFocus;
  final Manuscript? manuscript;
  final ValueChanged<NoteOption>? option;

  @override
  Size get preferredSize => const Size.fromHeight(56);

  Future<void> menu(BuildContext anchor) async {
    final w = anchor.words;
    final key = await showGlassMenu<NoteOption>(
      anchor,
      dismiss: w.commonClose,
      items: [
        GlassMenuItem(
          NoteOption.history,
          w.clientVersionHistory,
          Icons.history,
        ),
        null,
        GlassMenuItem(
          NoteOption.delete,
          w.clientDeleteNote,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (key != null && anchor.mounted) option?.call(key);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, t = Tones.of(context);

    return SpokenTurn(
      0,
      child: SafeArea(
        bottom: false,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 5, 16, 7),
          child: BarRow(
            gap: 12,
            leading: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Tooltip(
                  message: w.commonClose,
                  excludeFromSemantics: true,
                  child: GlassSurface(
                    child: circle(
                      w.commonClose,
                      Icons.close_rounded,
                      close,
                      flat: true,
                    ),
                  ),
                ),
                ?sidebar,
              ],
            ),
            title: RidingTitle(SmallTitle(title)),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                ListenableBuilder(
                  listenable: Listenable.merge([
                    ?manuscript,
                    promptFocus,
                    changes,
                  ]),
                  builder: (c, _) {
                    final buffer = promptFocus.hasFocus ? null : manuscript;
                    final edits = promptFocus.hasFocus
                        ? promptHistory
                        : history;
                    final stack = buffer?.state.undoManager;
                    final undo =
                        stack?.undoStack.isNonEmpty ?? edits.value.canUndo;
                    final redo =
                        stack?.redoStack.isNonEmpty ?? edits.value.canRedo;
                    if (saving || (!undo && !redo && option == null)) {
                      return const SizedBox.shrink();
                    }
                    return Padding(
                      padding: const EdgeInsetsDirectional.only(end: 10),
                      child: GlassSurface(
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (undo)
                              circle(
                                w.readerUndo,
                                Icons.undo,
                                buffer?.undo ?? edits.undo,
                                flat: true,
                              ),
                            if (redo)
                              circle(
                                w.notesRedo,
                                Icons.redo,
                                buffer?.redo ?? edits.redo,
                                flat: true,
                              ),
                            if (option != null)
                              Builder(
                                builder: (anchor) => Tooltip(
                                  message: w.notesNoteOptions,
                                  excludeFromSemantics: true,
                                  child: circle(
                                    w.notesNoteOptions,
                                    Icons.more_horiz,
                                    () => menu(anchor),
                                    flat: true,
                                    menu: true,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    );
                  },
                ),
                SizedBox(
                  height: 44,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 114),
                    child: TextButton(
                      style:
                          TextButton.styleFrom(
                            backgroundColor: t.ink,
                            foregroundColor: t.canvas,
                            disabledBackgroundColor: t.raised,
                            disabledForegroundColor: t.secondary,
                            padding: const EdgeInsets.symmetric(horizontal: 16),
                            textStyle: type(
                              onPhone(context, 17, 16),
                              weight: FontWeight.w600,
                            ),
                          ).copyWith(
                            side: WidgetStateProperty.resolveWith(
                              (now) => now.contains(WidgetState.focused)
                                  ? BorderSide(
                                      color: t.accent,
                                      width: 3,
                                      strokeAlign:
                                          BorderSide.strokeAlignOutside,
                                    )
                                  : null,
                            ),
                          ),
                      onPressed: saving ? null : save,
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Text(saving ? w.commonSaving : w.commonSave),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
