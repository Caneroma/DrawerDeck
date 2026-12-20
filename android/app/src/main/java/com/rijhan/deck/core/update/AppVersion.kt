package com.rijhan.deck.core.update

/** A plain X.Y.Z version. Pre-release and build suffixes are not parsed, so they never compare as updates. */
data class AppVersion(val major: Int, val minor: Int, val patch: Int) : Comparable<AppVersion> {
    override fun compareTo(other: AppVersion): Int =
        compareValuesBy(this, other, AppVersion::major, AppVersion::minor, AppVersion::patch)

    override fun toString(): String = "$major.$minor.$patch"

    companion object {
        private val PLAIN = Regex("""v?(\d{1,6})\.(\d{1,6})\.(\d{1,6})""")

        /** Accepts `1.2.0` and `v1.2.0` (surrounding spaces ignored). Anything else gives null. */
        fun parse(text: String): AppVersion? {
            val match = PLAIN.matchEntire(text.trim()) ?: return null
            val (major, minor, patch) = match.destructured
            return AppVersion(major.toInt(), minor.toInt(), patch.toInt())
        }
    }
}
