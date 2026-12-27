import 'package:material_ui/material_ui.dart';

import '../../../domain/chat_attachment.dart';
import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../i18n/language.dart';
import '../../live/stage/kept.dart';
import '../titles.dart';
import 'look.dart';

String pictureSource(BuildContext context, PageBlock block) {
  final picture = pictureOf(block);
  final known = picture == null ? '' : keptSource(context, picture);
  return known.isEmpty && block.spot != null
      ? context.words.pagesOpenPassage
      : known;
}

ChatAttachment pictureAsked(
  BuildContext context,
  NotePage page,
  PageBlock block,
) {
  final picture = pictureOf(block);
  final said = block.text.trim();
  final drawn = pictureWords(block);
  final words = [
    for (final word in drawn)
      if (!said.contains(word.text.trim())) word.text.trim(),
  ];
  final quote = picture?['quote'];
  final source = picture == null ? '' : keptSource(context, picture);
  final title =
      picture?['title'] ??
      drawn.where((word) => word.role == WordRole.title).firstOrNull?.text;
  return ChatAttachment(
    kind: AttachmentKind.picture,
    title: ChatAttachment.excerpt(
      title is String && title.trim().isNotEmpty ? title : said,
    ),
    scope: context.words.pagesPictureOn(pageTitle(context.words, page.card)),
    body: ChatAttachment.clip(
      [
        said,
        if (words.isNotEmpty) words.join('; '),
        if (quote is String && !said.contains(quote.trim())) quote.trim(),
        if (source.isNotEmpty) source,
      ].join('\n'),
      ChatAttachment.quoteLimit,
    ),
    book: _bookOf(block) ?? page.card.book,
    from: '${page.card.id}/${block.id}',
  );
}

String? _bookOf(PageBlock block) => [
  for (final source in block.sources)
    if (source['book'] case final String book) book,
].firstOrNull;

void openPictureLarge(
  BuildContext context,
  PageBlock block,
  PageLook look, {
  required VoidCallback words,
  VoidCallback? ask,
  VoidCallback? visit,
}) => openKept(
  context,
  [
    {...?pictureOf(block), 'plain': block.text},
  ],
  look.tint,
  0,
  visit: visit,
  acts: [
    if (ask != null)
      (context.words.composerQuoteAnswer, Icons.chat_bubble_outline, ask),
    (context.words.pagesChangeWords, Icons.edit_outlined, words),
  ],
);
