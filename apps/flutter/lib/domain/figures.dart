final _marks = RegExp(r'(?<=\d)[.,](?=\d)');

String figuresIn(String language, String written) => language == 'es'
    ? written.replaceAllMapped(_marks, (m) => m[0] == '.' ? ',' : '.')
    : written;
