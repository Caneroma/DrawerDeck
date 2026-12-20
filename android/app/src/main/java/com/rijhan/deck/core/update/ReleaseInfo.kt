package com.rijhan.deck.core.update

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/** The newest published release, as far as the app needs it. */
data class LatestRelease(val version: AppVersion, val notes: String, val pageUrl: String)

/** Longest release note kept. The About notes are a short summary, not the full changelog. */
const val UPDATE_NOTES_MAX_CHARS = 600

private const val API_PREFIX = "https://api.github.com/repos/"
private val REPO_PATTERN = Regex("[A-Za-z0-9_.-]{1,100}/[A-Za-z0-9_.-]{1,100}")

/** True for `owner/name` with only plain name characters. */
fun isValidRepo(repo: String): Boolean = REPO_PATTERN.matches(repo)

/** GitHub's latest-release endpoint for [repo], or null when the repo name is malformed. */
fun releaseApiUrl(repo: String): String? =
    if (isValidRepo(repo)) "${API_PREFIX}$repo/releases/latest" else null

/** Only the https latest-release endpoint on api.github.com is ever requested, with no query. */
fun isAllowedApiUrl(url: String): Boolean =
    url.startsWith(API_PREFIX) && url.endsWith("/releases/latest") && !url.contains('?') && !url.contains('#')

/**
 * Reads the GitHub release JSON. Drafts, pre-releases and tags that are not plain X.Y.Z give
 * null, so the caller treats them as no usable answer.
 */
fun parseLatestRelease(json: String, repo: String): LatestRelease? {
    if (!isValidRepo(repo)) return null
    val root = try {
        Json.parseToJsonElement(json) as? JsonObject
    } catch (_: Exception) {
        null
    } ?: return null
    if (root.flag("draft") || root.flag("prerelease")) return null
    val tag = root.text("tag_name")?.trim() ?: return null
    val version = AppVersion.parse(tag) ?: return null
    return LatestRelease(
        version = version,
        notes = clipNotes(root.text("body").orEmpty()),
        pageUrl = "https://github.com/$repo/releases/tag/$tag",
    )
}

/** Trims the notes and keeps at most [UPDATE_NOTES_MAX_CHARS] characters without splitting a surrogate pair. */
fun clipNotes(body: String): String {
    val trimmed = body.trim()
    if (trimmed.length <= UPDATE_NOTES_MAX_CHARS) return trimmed
    var end = UPDATE_NOTES_MAX_CHARS
    if (trimmed[end - 1].isHighSurrogate()) end -= 1
    return trimmed.substring(0, end).trimEnd()
}

private fun JsonObject.flag(key: String): Boolean =
    (this[key] as? JsonPrimitive)?.booleanOrNull == true

private fun JsonObject.text(key: String): String? =
    (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

