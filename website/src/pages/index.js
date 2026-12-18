import clsx from 'clsx';
import Link from '@docusaurus/Link';
import Layout from '@theme/Layout';
import Heading from '@theme/Heading';
import styles from './index.module.css';

const features = [
  {
    title: 'Watch the cluster',
    text: 'Pods, workloads, nodes, services, events, storage, certificates, and every listable API, including custom resources.',
  },
  {
    title: 'Compare logs',
    text: 'Open two to four pods side by side, search every pane, and jump between matches without losing the surrounding lines.',
  },
  {
    title: 'Debug in place',
    text: 'Describe a pod, open a shell, run kubectl, port-forward, and inspect YAML without leaving the terminal.',
  },
];

export default function Home() {
  return (
    <Layout
      title="Kubernetes TUI"
      description="Fakos is a terminal UI for Kubernetes with live metrics, pod debugging, and side-by-side log comparison.">
      <header className={clsx('hero hero--fakos', styles.hero)}>
        <div className="container">
          <div className="hero__mark">Φ</div>
          <Heading as="h1" className="hero__title">
            Fakos
          </Heading>
          <p className="hero__subtitle">
            A terminal UI for Kubernetes. Switch context, watch the cluster, and compare logs in one screen.
          </p>
          <div className={styles.buttons}>
            <Link className="button button--primary button--lg" to="/docs/installation">
              Install Fakos
            </Link>
            <Link className="button button--secondary button--lg" to="/docs/intro">
              Read the docs
            </Link>
          </div>
        </div>
      </header>
      <main className="container">
        <div className="feature-grid">
          {features.map((feature) => (
            <section className="feature-card" key={feature.title}>
              <Heading as="h3">{feature.title}</Heading>
              <p>{feature.text}</p>
            </section>
          ))}
        </div>
      </main>
    </Layout>
  );
}
