import styles from './SyntheticBadge.module.css'

/** Shown on every screen: nothing in this app describes a real place or person. */
export function SyntheticBadge() {
  return (
    <span className={styles.badge} title="Nimbrook and everything in it is generated. No real places, people or costs.">
      Synthetic world
    </span>
  )
}
