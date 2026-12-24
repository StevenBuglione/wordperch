const lineBreak = '\u200b';

String breakable(String address) =>
    address.replaceAllMapped(RegExp('[.-]'), (mark) => '${mark[0]}$lineBreak');
