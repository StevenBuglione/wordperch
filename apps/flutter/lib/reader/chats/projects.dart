import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoAlertDialog, showCupertinoDialog;
import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_projects.dart';
import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/dialog_choice.dart';
import '../../ui/glass_menu.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_glyph.dart';
import '../chat/phone_sheet.dart';
import '../components.dart' show humanError, toast;
import '../i18n/language.dart';
import 'cover.dart';
import 'group.dart';
import 'heading.dart';
import 'project_sheet.dart';
import 'rooms.dart';

Future<ChatProject?> newProject(
  BuildContext context,
  ChatRooms rooms, {
  List<ChatVolume> books = const [],
  String name = '',
}) => showProjectSheet(
  context,
  rooms.desk.session,
  (name, goal, books) => rooms.make(name, goal: goal, books: books),
  books: books,
  name: name,
);

Future<void> editProject(
  BuildContext context,
  ChatRooms rooms,
  ChatProject project,
) => showProjectSheet(context, rooms.desk.session, (name, goal, books) async {
  final same =
      books.length == project.books.length && books.every(project.holds);
  await rooms.reshape(
    project,
    name: name,
    goal: goal,
    books: same ? null : books,
  );
  return project;
}, project: project);

Future<void> deleteProject(
  BuildContext context,
  ChatRooms rooms,
  ChatProject project,
) async {
  final w = context.words;
  final chats = await showCupertinoDialog<bool>(
    context: context,
    builder: (c) => CupertinoAlertDialog(
      title: dialogWords(w.aiProjectDeleteTitle),
      content: dialogWords(w.aiProjectDeleteBody),
      actions: [
        DialogChoice(
          isDefaultAction: true,
          onPressed: () => Navigator.pop(c, false),
          child: dialogWords(w.aiProjectKeepChats),
        ),
        DialogChoice(
          isDestructiveAction: true,
          onPressed: () => Navigator.pop(c, true),
          child: dialogWords(w.aiProjectDeleteChats),
        ),
        DialogChoice(
          onPressed: () => Navigator.pop(c),
          child: dialogWords(w.commonCancel),
        ),
      ],
    ),
  );
  if (chats == null || !context.mounted) return;
  try {
    await rooms.disband(project, chats: chats);
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
  }
}

class ProjectMenu extends StatelessWidget {
  const ProjectMenu(this.rooms, this.project, {super.key});
  final ChatRooms rooms;
  final ChatProject project;

  Future<void> _open(BuildContext context) async {
    final w = context.words;
    final edit = await showGlassMenu<bool>(
      context,
      dismiss: w.commonClose,
      items: [
        GlassMenuItem(true, w.aiProjectEdit, Icons.edit_outlined),
        null,
        GlassMenuItem(
          false,
          w.aiProjectDelete,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (edit == null || !context.mounted) return;
    await (edit ? editProject : deleteProject)(context, rooms, project);
  }

  @override
  Widget build(BuildContext context) => GlassSurface(
    child: Builder(
      builder: (anchor) => circle(
        context.words.libraryMore,
        Icons.more_horiz,
        () => unawaited(_open(anchor)),
        flat: true,
        size: 46,
      ),
    ),
  );
}

class ProjectsRow extends StatelessWidget {
  const ProjectsRow(this.rooms, this.enter, {super.key});
  final ChatRooms rooms;
  final ValueChanged<ChatRoom> enter;

  Future<void> _new(BuildContext context) async {
    final made = await newProject(context, rooms);
    if (made != null) enter(ProjectRoom(made));
  }

  @override
  Widget build(BuildContext context) {
    final projects = rooms.projects;
    if (projects == null) return const SizedBox.shrink();
    final w = context.words;
    final tone = Tones.of(context);
    final fresh = Press(
      w.aiProjectNew,
      () => unawaited(_new(context)),
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 10),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 8,
          children: [
            WpGlyph(Icons.add, size: 19, color: tone.accent),
            ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: MediaQuery.sizeOf(context).width * .5,
              ),
              child: text(
                w.aiProjectNew,
                17,
                weight: FontWeight.w500,
                color: tone.accent,
                phone: PhoneText.body,
              ),
            ),
          ],
        ),
      ),
      grow: false,
      radius: 10,
    );
    if (projects.isEmpty) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 14),
        child: Align(alignment: AlignmentDirectional.centerStart, child: fresh),
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 26),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _Heading(w.aiProjects, fresh),
          gap(8),
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 20,
              children: [
                for (final project in projects)
                  _Tile(rooms, project, () => enter(ProjectRoom(project))),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile(this.rooms, this.project, this.open);
  final ChatRooms rooms;
  final ChatProject project;
  final VoidCallback open;

  static const _width = 112.0;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final w = context.words;
    final width =
        _width *
        (MediaQuery.textScalerOf(context).scale(16) / 16).clamp(1, 1.5);
    final chats = project.chats == 0
        ? null
        : w.aiProjectChats(project.chats, project.chats);
    final unread =
        rooms.chats?.any((c) => c.project == project.id && c.unread) ?? false;
    return Press(
      [project.name, ?chats].join('. '),
      open,
      SizedBox(
        width: width,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ProjectCovers(rooms, project, _width),
            gap(project.books.length > 1 ? 0 : 9),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 6,
              children: [
                Expanded(
                  child: text(
                    project.name,
                    16,
                    weight: FontWeight.w600,
                    lines: width > _width ? 3 : 2,
                    height: 1.2,
                    tracking: -.2,
                    phone: PhoneText.second,
                  ),
                ),
                if (unread)
                  Container(
                    margin: const EdgeInsets.only(top: 6),
                    width: 8,
                    height: 8,
                    decoration: BoxDecoration(
                      color: tone.accent,
                      shape: BoxShape.circle,
                    ),
                  ),
              ],
            ),
            if (chats != null)
              text(chats, 14, color: tone.secondary, phone: PhoneText.note),
          ],
        ),
      ),
      grow: false,
      radius: 10,
    );
  }
}

class ProjectShelf extends StatelessWidget {
  const ProjectShelf(this.rooms, this.project, {super.key});
  final ChatRooms rooms;
  final ChatProject project;

  static const _width = 92.0;

  void _open(BuildContext context, ProjectBook book) {
    if (book.standing == BookAccess.closed) {
      return toast(context, context.words.aiProjectClosed(book.title));
    }
    rooms.desk.session.showBook?.call(
      CatalogBook.fromJson({'id': book.id, 'title': book.title, 'library': ''}),
    );
  }

  Future<void> _remove(BuildContext context, ProjectBook book) async {
    try {
      await rooms.reshape(
        project,
        books: [
          for (final other in project.books)
            if (other.id != book.id) other.id,
        ],
      );
    } on Object catch (error) {
      if (context.mounted) toast(context, humanError(error));
    }
  }

  Future<void> _menu(BuildContext context, ProjectBook book) async {
    final w = context.words;
    final open = await showGlassMenu<bool>(
      context,
      dismiss: w.commonClose,
      origin: AlignmentDirectional.topStart,
      items: [
        if (book.standing != BookAccess.closed)
          GlassMenuItem(true, w.notesOpenBook, Icons.menu_book_outlined),
        GlassMenuItem(
          false,
          w.aiProjectRemoveBook,
          Icons.remove_circle_outline,
          destructive: true,
        ),
      ],
    );
    if (open == null || !context.mounted) return;
    open ? _open(context, book) : await _remove(context, book);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: 26),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _Heading(
            w.aiProjectBooks,
            Press(
              w.aiProjectChangeBooks,
              () => unawaited(editProject(context, rooms, project)),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 10),
                child: text(
                  w.aiProjectChangeBooks,
                  17,
                  weight: FontWeight.w500,
                  color: tone.accent,
                  phone: PhoneText.body,
                ),
              ),
              grow: false,
              radius: 10,
            ),
          ),
          gap(8),
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 16,
              children: [
                for (final book in project.books) _book(context, tone, book),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _book(BuildContext context, Tones tone, ProjectBook book) => Builder(
    key: ValueKey(book.id),
    builder: (anchor) => Semantics(
      customSemanticsActions: {
        CustomSemanticsAction(label: context.words.aiProjectRemoveBook): () =>
            unawaited(_remove(context, book)),
      },
      child: Press(
        book.title,
        () => _open(context, book),
        SizedBox(
          width: _width,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Stack(
                children: [
                  ChatCover(rooms.desk.session, book.volume, _width),
                  if (book.standing == BookAccess.closed)
                    Positioned.fill(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: tone.canvas.withValues(alpha: .62),
                          borderRadius: BorderRadius.circular(UiCorner.small),
                        ),
                      ),
                    ),
                ],
              ),
              gap(9),
              text(
                book.title,
                14,
                lines: 2,
                height: 1.2,
                color: tone.coverCaption,
                phone: PhoneText.note,
              ),
            ],
          ),
        ),
        onLongPress: () => unawaited(_menu(anchor, book)),
        grow: false,
        radius: 8,
      ),
    ),
  );
}

class _Heading extends StatelessWidget {
  const _Heading(this.name, this.act);
  final String name;
  final Widget act;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 20),
    child: MediaQuery.textScalerOf(context).scale(17) > 26
        ? Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [ChatHeading(name), act],
          )
        : Row(
            children: [
              Expanded(child: ChatHeading(name)),
              act,
            ],
          ),
  );
}

class ProjectCovers extends StatelessWidget {
  const ProjectCovers(this.rooms, this.project, this.width, {super.key});
  final ChatRooms rooms;
  final ChatProject project;
  final double width;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    if (project.books.isEmpty) {
      return Container(
        width: width,
        height: width * jacket,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: tone.control,
          borderRadius: BorderRadius.circular(8),
        ),
        child: WpGlyph(
          Icons.auto_stories_outlined,
          size: width * .3,
          color: tone.secondary,
        ),
      );
    }
    return RoomCover(
      CoverFan(rooms.desk.session, project.volumes, width),
      '${('project', project.id)}',
    );
  }
}

Future<void> moveChat(
  BuildContext context,
  ChatRooms rooms,
  SavedChat chat,
) async {
  final to = await showChatSheet<ChatProject>(
    context,
    context.words.aiProjectMove,
    (scroll) => _Choices(rooms, chat, scroll),
  );
  if (to == null || !context.mounted) return;
  await placeChat(context, rooms, chat, to);
}

Future<void> placeChat(
  BuildContext context,
  ChatRooms rooms,
  SavedChat chat,
  ChatProject? to,
) async {
  try {
    await rooms.move(chat, to);
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
  }
}

class _Choices extends StatelessWidget {
  const _Choices(this.rooms, this.chat, this.scroll);
  final ChatRooms rooms;
  final SavedChat chat;
  final ScrollController scroll;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final book = chat.books.firstOrNull;
    Widget row(Widget face, String name, String? detail, VoidCallback run) =>
        Press(
          name,
          run,
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
            child: Row(
              spacing: 16,
              children: [
                SizedBox(width: 56, child: face),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 3,
                    children: [
                      text(
                        name,
                        18,
                        weight: FontWeight.w600,
                        lines: 2,
                        phone: PhoneText.body,
                      ),
                      if (detail != null)
                        text(
                          detail,
                          15,
                          lines: 2,
                          color: tone.secondary,
                          phone: PhoneText.second,
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          grow: false,
          radius: UiCorner.cell,
        );
    return ListView(
      controller: scroll,
      padding: EdgeInsets.fromLTRB(
        8,
        6,
        8,
        28 + MediaQuery.viewPaddingOf(context).bottom,
      ),
      children: [
        row(
          Container(
            height: 56,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: tone.control,
              borderRadius: BorderRadius.circular(14),
            ),
            child: WpGlyph(Icons.add, size: 24, color: tone.accent),
          ),
          w.aiProjectNew,
          null,
          () async {
            final made = await newProject(context, rooms, books: chat.books);
            if (made != null && context.mounted) leavePage(context, made);
          },
        ),
        for (final project in rooms.projects ?? const <ChatProject>[])
          if (project.id != chat.project)
            row(ProjectCovers(rooms, project, 56), project.name, switch (book) {
              (:final id?, :final title) when !project.holds(id) =>
                project.full ? w.aiProjectLimit : w.aiProjectAdds(title),
              _ => null,
            }, () => Navigator.pop(context, project)),
      ],
    );
  }
}
