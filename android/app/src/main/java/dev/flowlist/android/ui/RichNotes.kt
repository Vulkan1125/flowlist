package dev.flowlist.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import java.io.File

/** One styled run inside a rich note line. */
data class RichTextStyle(
    val bold: Boolean = false,
    val italic: Boolean = false,
    val strike: Boolean = false,
    val underline: Boolean = false,
    val code: Boolean = false,
)

data class RichInline(
    val text: String,
    val style: RichTextStyle = RichTextStyle(),
)

/** The Markdown subset the Mac notes editor renders. */
sealed interface RichBlock {
    data class Paragraph(val inlines: List<RichInline>) : RichBlock
    data class Heading(val level: Int, val inlines: List<RichInline>) : RichBlock
    data class Bullet(val level: Int, val inlines: List<RichInline>) : RichBlock
    data class Numbered(val number: Int, val level: Int, val inlines: List<RichInline>) : RichBlock
    data class Quote(val inlines: List<RichInline>) : RichBlock
    data class Image(val alt: String, val path: String) : RichBlock
    data object Rule : RichBlock
    data object Blank : RichBlock
}

/** True when a note contains anything the rich renderer would style. Plain
 * notes keep their simple text look. */
fun isRichNote(notes: String): Boolean =
    parseRichNotes(notes).any { block ->
        when (block) {
            is RichBlock.Paragraph -> block.inlines.any { it.style != RichTextStyle() }
            else -> true
        }
    }

/** Parse the shared Markdown-backed note format into display blocks. */
fun parseRichNotes(notes: String): List<RichBlock> {
    val lines = notes.lines()
    val blocks = mutableListOf<RichBlock>()
    var index = 0
    while (index < lines.size) {
        val raw = lines[index]
        val line = raw.trimEnd()
        var leading = 0
        for (ch in line) {
            if (ch == ' ') leading += 1 else if (ch == '\t') leading += 2 else break
        }
        val level = (leading / 2).coerceAtMost(6)
        val trimmed = line.trimStart()
        when {
            trimmed.isEmpty() -> blocks.add(RichBlock.Blank)
            trimmed == "---" || trimmed == "***" -> blocks.add(RichBlock.Rule)
            heading(trimmed) != null -> {
                val (headingLevel, rest) = heading(trimmed)!!
                blocks.add(RichBlock.Heading(headingLevel, parseInline(rest, RichTextStyle())))
            }
            isBullet(trimmed) -> {
                val rest = trimmed.removePrefix("- ")
                    .removePrefix("* ")
                    .removePrefix("+ ")
                    .let { if (it == trimmed) trimmed.substring(1) else it }
                val (text, next) = joinContinuation(lines, index, rest, raw.endsWith("  "))
                index = next
                blocks.add(RichBlock.Bullet(level, parseInline(text, RichTextStyle())))
            }
            numbered(trimmed) != null -> {
                val (number, rest) = numbered(trimmed)!!
                val (text, next) = joinContinuation(lines, index, rest, raw.endsWith("  "))
                index = next
                blocks.add(RichBlock.Numbered(number, level, parseInline(text, RichTextStyle())))
            }
            trimmed.startsWith("> ") -> {
                val (text, next) = joinContinuation(
                    lines,
                    index,
                    trimmed.removePrefix("> "),
                    raw.endsWith("  "),
                )
                index = next
                blocks.add(RichBlock.Quote(parseInline(text, RichTextStyle())))
            }
            parseImage(trimmed)?.let { it.third == trimmed.length } == true -> {
                val (alt, path, _) = parseImage(trimmed)!!
                blocks.add(RichBlock.Image(alt, path))
            }
            else -> {
                val (text, next) = joinContinuation(lines, index, line, raw.endsWith("  "))
                index = next
                blocks.add(RichBlock.Paragraph(parseInline(text, RichTextStyle())))
            }
        }
        index += 1
    }
    return renumberLists(blocks)
}

private fun isBullet(trimmed: String): Boolean =
    trimmed == "-" || trimmed == "*" || trimmed == "+" ||
        trimmed.startsWith("- ") || trimmed.startsWith("* ") || trimmed.startsWith("+ ")

private fun joinContinuation(
    lines: List<String>,
    startIndex: Int,
    initial: String,
    initialHardBreak: Boolean,
): Pair<String, Int> {
    var text = initial
    var hardBreak = initialHardBreak
    var index = startIndex
    while (index + 1 < lines.size) {
        val nextRaw = lines[index + 1]
        val next = nextRaw.trimEnd()
        if (next.trim().isEmpty() || startsBlock(next.trimStart())) break
        index += 1
        when {
            text.endsWith("\\") -> text = text.dropLast(1) + "\n"
            hardBreak -> text += "\n"
            else -> text += " "
        }
        text += next.trimStart()
        hardBreak = nextRaw.endsWith("  ")
    }
    return text to index
}

private fun startsBlock(trimmed: String): Boolean {
    if (trimmed == "---" || trimmed == "***") return true
    if (heading(trimmed) != null) return true
    if (isBullet(trimmed)) return true
    if (numbered(trimmed) != null) return true
    if (trimmed.startsWith("> ")) return true
    val image = parseImage(trimmed)
    return image != null && image.third == trimmed.length
}

private fun renumberLists(blocks: List<RichBlock>): List<RichBlock> {
    val counters = IntArray(7)
    var lastListLevel: Int? = null
    var inList = false
    return blocks.map { block ->
        when (block) {
            is RichBlock.Numbered -> {
                val level = block.level.coerceAtMost(6)
                if (!inList) counters.fill(0)
                if (level == 0) {
                    if (counters[0] == 0) {
                        counters[0] = block.number.coerceAtLeast(1)
                    } else {
                        counters[0] += 1
                    }
                } else if (counters[level] == 0 || (lastListLevel != null && lastListLevel < level)) {
                    counters[level] = 1
                } else {
                    counters[level] += 1
                }
                for (i in level + 1 until counters.size) counters[i] = 0
                lastListLevel = level
                inList = true
                block.copy(number = counters[level])
            }
            is RichBlock.Bullet -> {
                val level = block.level.coerceAtMost(6)
                if (!inList) counters.fill(0)
                for (i in level until counters.size) counters[i] = 0
                lastListLevel = level
                inList = true
                block
            }
            RichBlock.Blank -> block
            else -> {
                counters.fill(0)
                lastListLevel = null
                inList = false
                block
            }
        }
    }
}

private fun heading(line: String): Pair<Int, String>? {
    val hashes = line.takeWhile { it == '#' }.length
    if (hashes !in 1..6) return null
    if (line.length <= hashes || line[hashes] != ' ') return null
    return hashes to line.substring(hashes + 1)
}

private fun numbered(line: String): Pair<Int, String>? {
    val dot = line.indexOf('.')
    if (dot <= 0) return null
    val marker = line.substring(0, dot)
    val rest = line.substring(dot + 1)
    val content = when {
        rest.isEmpty() -> ""
        rest.startsWith(" ") -> rest.substring(1)
        else -> return null
    }
    val value = markerValue(marker) ?: return null
    return value to content
}

private fun markerValue(marker: String): Int? {
    if (marker.all { it.isDigit() } && marker.isNotEmpty()) return marker.toIntOrNull()
    if (marker.length == 1 && marker[0].isLetter()) {
        return marker[0].lowercaseChar() - 'a' + 1
    }
    return romanValue(marker)
}

private fun romanValue(marker: String): Int? {
    var total = 0
    var previous = 0
    for (ch in marker.reversed()) {
        val value = when (ch.lowercaseChar()) {
            'i' -> 1
            'v' -> 5
            'x' -> 10
            'l' -> 50
            'c' -> 100
            'd' -> 500
            'm' -> 1000
            else -> return null
        }
        if (value < previous) {
            if (total < value) return null
            total -= value
        } else {
            total += value
            previous = value
        }
    }
    return total.takeIf { it > 0 }
}

private fun parseInline(text: String, base: RichTextStyle): List<RichInline> {
    val out = mutableListOf<RichInline>()
    val plain = StringBuilder()
    fun flush() {
        if (plain.isNotEmpty()) {
            out.add(RichInline(plain.toString(), base))
            plain.clear()
        }
    }
    var index = 0
    while (index < text.length) {
        val rest = text.substring(index)
        val markers = listOf("**", "__", "++", "~~", "*", "_", "`")
        var matched = false
        for (marker in markers) {
            if (!rest.startsWith(marker)) continue
            val inner = wrapped(rest, marker) ?: continue
            val (content, consumed) = inner
            flush()
            when (marker) {
                "**", "__" -> out.addAll(parseInline(content, base.copy(bold = true)))
                "++" -> out.addAll(parseInline(content, base.copy(underline = true)))
                "~~" -> out.addAll(parseInline(content, base.copy(strike = true)))
                "*", "_" -> out.addAll(parseInline(content, base.copy(italic = true)))
                "`" -> out.add(RichInline(content, base.copy(code = true)))
            }
            index += consumed
            matched = true
            break
        }
        if (matched) continue
        plain.append(text[index])
        index += 1
    }
    flush()
    return out
}

private fun wrapped(text: String, marker: String): Pair<String, Int>? {
    if (!text.startsWith(marker)) return null
    val inner = text.substring(marker.length)
    val close = inner.indexOf(marker)
    if (close < 0) return null
    return inner.substring(0, close) to (marker.length + close + marker.length)
}

private fun parseImage(text: String): Triple<String, String, Int>? {
    if (!text.startsWith("![")) return null
    val inner = text.substring(2)
    val close = inner.indexOf("](")
    if (close < 0) return null
    val alt = inner.substring(0, close)
    val tail = inner.substring(close + 2)
    val end = tail.indexOf(')')
    if (end < 0) return null
    return Triple(alt, tail.substring(0, end), close + end + 5)
}

private fun numberedLabel(number: Int, level: Int): String = when (level) {
    0 -> "$number."
    1 -> {
        val index = number - 1
        if (index in 0 until 26) "${'a' + index}." else "$number."
    }
    2 -> {
        val values = listOf("i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii")
        "${values[number.coerceIn(1, 12) - 1]}."
    }
    else -> "$number."
}

@Composable
private fun renderInlines(
    inlines: List<RichInline>,
    colors: FlowColors,
    colored: Boolean,
    dark: Boolean,
): AnnotatedString = remember(inlines, colors, colored, dark) {
    buildAnnotatedString {
        inlines.forEach { inline ->
            val style = inline.style
            val decorations = buildList {
                if (style.strike) add(TextDecoration.LineThrough)
                if (style.underline) add(TextDecoration.Underline)
            }
            withStyle(
                SpanStyle(
                    fontWeight = if (style.bold) FontWeight.Bold else null,
                    fontStyle = if (style.italic) FontStyle.Italic else null,
                    textDecoration = if (decorations.isEmpty()) null else TextDecoration.combine(decorations),
                    fontFamily = if (style.code) FontFamily.Monospace else null,
                    color = if (style.code && colored) {
                        if (dark) Color(0xFFD2A8FF) else Color(0xFF8250DF)
                    } else {
                        Color.Unspecified
                    },
                    background = if (style.code) colors.accent.copy(alpha = 0.10f) else Color.Unspecified,
                ),
            ) {
                append(inline.text)
            }
        }
    }
}

/** Render notes with the same headings, lists, quotes, emphasis and inline
 * image references as the Mac inspector. */
@Composable
fun RichNotes(
    notes: String,
    modifier: Modifier = Modifier,
    color: Color = flow.ink,
    baseSize: TextUnit = 15.sp,
    baseLineHeight: TextUnit = 22.sp,
    colored: Boolean = true,
) {
    val colors = flow
    val dark = colors.background.luminance() < 0.5f
    val blocks = remember(notes) { parseRichNotes(notes) }
    val paragraphStyle = TextStyle(fontSize = baseSize, lineHeight = baseLineHeight, color = color)
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        blocks.forEach { block ->
            when (block) {
                RichBlock.Blank -> Spacer(modifier = Modifier.height(4.dp))
                RichBlock.Rule -> Hairline(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp))
                is RichBlock.Paragraph -> Text(
                    text = renderInlines(block.inlines, colors, colored, dark),
                    style = paragraphStyle,
                )
                is RichBlock.Heading -> {
                    val (size, lineHeight) = when (block.level) {
                        1 -> (baseSize.value + 5f).sp to (baseLineHeight.value + 6f).sp
                        2 -> (baseSize.value + 3f).sp to (baseLineHeight.value + 3f).sp
                        else -> (baseSize.value + 1f).sp to (baseLineHeight.value + 1f).sp
                    }
                    val headingColor = if (colored) {
                        when (block.level) {
                            1 -> if (dark) Color(0xFF79B8FF) else Color(0xFF1F6FEB)
                            2 -> if (dark) Color(0xFF7EE787) else Color(0xFF1A7F37)
                            else -> if (dark) Color(0xFFE3B341) else Color(0xFF9A6700)
                        }
                    } else {
                        color
                    }
                    Text(
                        text = renderInlines(block.inlines, colors, colored, dark),
                        style = TextStyle(
                            fontSize = size,
                            lineHeight = lineHeight,
                            fontWeight = FontWeight.Bold,
                            color = headingColor,
                        ),
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                is RichBlock.Bullet -> RichListRow(
                    marker = "•",
                    level = block.level,
                    inlines = block.inlines,
                    colors = colors,
                    style = paragraphStyle,
                    colored = colored,
                    dark = dark,
                )
                is RichBlock.Numbered -> RichListRow(
                    marker = numberedLabel(block.number, block.level),
                    level = block.level,
                    inlines = block.inlines,
                    colors = colors,
                    style = paragraphStyle,
                    colored = colored,
                    dark = dark,
                )
                is RichBlock.Quote -> Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(IntrinsicSize.Min)
                        .padding(vertical = 2.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .width(2.dp)
                            .fillMaxHeight()
                            .background(
                                if (colored) {
                                    colors.accent.copy(alpha = 0.7f)
                                } else {
                                    colors.faint.copy(alpha = 0.5f)
                                },
                            ),
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = renderInlines(block.inlines, colors, colored, dark),
                        style = paragraphStyle.copy(color = colors.faint),
                        modifier = Modifier.weight(1f),
                    )
                }
                is RichBlock.Image -> RichImage(block.alt, block.path, colors)
            }
        }
    }
}

@Composable
private fun RichListRow(
    marker: String,
    level: Int,
    inlines: List<RichInline>,
    colors: FlowColors,
    style: TextStyle,
    colored: Boolean,
    dark: Boolean,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = (level.coerceAtMost(6) * 14).dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = marker,
            style = style.copy(
                color = if (colored) {
                    if (dark) Color(0xFFD2A8FF) else Color(0xFF8250DF)
                } else {
                    colors.faint
                },
            ),
            textAlign = TextAlign.End,
            modifier = Modifier.width(24.dp),
        )
        Spacer(modifier = Modifier.width(8.dp))
        Text(
            text = renderInlines(inlines, colors, colored, dark),
            style = style,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun RichImage(alt: String, path: String, colors: FlowColors) {
    if (path.startsWith("http://") || path.startsWith("https://")) {
        Text(
            text = alt.ifEmpty { path },
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
        )
        return
    }
    val file = remember(path) { File(path) }
    if (file.isFile) {
        AsyncImage(
            model = file,
            contentDescription = alt.ifEmpty { null },
            contentScale = ContentScale.Fit,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 300.dp)
                .clip(RoundedCornerShape(8.dp))
                .padding(vertical = 2.dp),
        )
    } else {
        Text(
            text = "Image: ${alt.ifEmpty { path }}",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
        )
    }
}
