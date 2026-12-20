package com.rijhan.deck.core.update

/** Outcome of one HTTP GET. Only a 2xx body with readable text is [Body]. Redirects are never followed. */
sealed interface HttpReply {
    data class Body(val text: String) : HttpReply
    data object Failed : HttpReply
}

/** The network seam. The real one is [OkHttpReleaseHttp]; tests use a fake. */
fun interface ReleaseHttp {
    suspend fun getLatestRelease(url: String): HttpReply
}

sealed interface CheckResult {
    data object UpToDate : CheckResult
    data class Available(val release: LatestRelease) : CheckResult
    data object Failed : CheckResult
}

/**
 * One check against GitHub's latest release. Any problem (bad repo, transport error, unreadable
 * answer, draft or pre-release) is [CheckResult.Failed], never an exception.
 */
suspend fun checkForUpdates(http: ReleaseHttp, repo: String, current: AppVersion): CheckResult {
    val url = releaseApiUrl(repo) ?: return CheckResult.Failed
    if (!isAllowedApiUrl(url)) return CheckResult.Failed
    val body = (http.getLatestRelease(url) as? HttpReply.Body)?.text ?: return CheckResult.Failed
    val release = parseLatestRelease(body, repo) ?: return CheckResult.Failed
    return if (release.version > current) CheckResult.Available(release) else CheckResult.UpToDate
}
